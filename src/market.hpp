#pragma once

#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <winhttp.h>
#include "diagnostics.hpp"

#include <algorithm>
#include <atomic>
#include <charconv>
#include <chrono>
#include <cmath>
#include <cstdint>
#include <cwchar>
#include <mutex>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include <nlohmann/json.hpp>

#ifdef _MSC_VER
#pragma comment(lib, "winhttp.lib")
#endif

namespace pd {

class NetworkGate {
    std::atomic<std::uint64_t> state_{0};

public:
    void enable(bool enabled) {
        auto state = state_.load();
        while (static_cast<bool>(state & 1) != enabled &&
               !state_.compare_exchange_weak(state, state + 1)) {}
    }

    std::uint64_t state() const { return state_.load(); }
};

inline thread_local NetworkGate* gate = nullptr;

struct Coin {
    std::string mint, symbol, name;
    double price = 0;
    double cap = 0;
    double change = 0;
    double liquidity = 0;
};

namespace market_detail {

using Json = nlohmann::json;
using Clock = std::chrono::steady_clock;

struct NetworkOperation {
    const NetworkGate* owner = gate;
    std::uint64_t initial = owner ? owner->state() : 1;

    bool active() const { return !owner || ((initial & 1) && owner->state() == initial); }
};

struct HttpHandle {
    HINTERNET value;

    explicit HttpHandle(HINTERNET handle) : value(handle) {}
    HttpHandle(const HttpHandle&) = delete;
    HttpHandle& operator=(const HttpHandle&) = delete;
    ~HttpHandle() {
        if (value) WinHttpCloseHandle(value);
    }
    explicit operator bool() const { return value != nullptr; }
};

struct Provider {
    const wchar_t* host;
    std::mutex mutex;
    Clock::time_point retryAt{};

    explicit Provider(const wchar_t* hostname) : host(hostname) {}

    bool ready() {
        std::lock_guard lock(mutex);
        return Clock::now() >= retryAt;
    }

    void throttle(HINTERNET request) {
        long seconds = 60;
        wchar_t retryAfter[64]{};
        DWORD size = sizeof(retryAfter);
        if (WinHttpQueryHeaders(request, WINHTTP_QUERY_CUSTOM, L"Retry-After",
                                retryAfter, &size, WINHTTP_NO_HEADER_INDEX)) {
            wchar_t* end = nullptr;
            const auto delay = std::wcstol(retryAfter, &end, 10);
            if (end != retryAfter && *end == L'\0' && delay >= 0) {
                seconds = delay;
            } else {
                SYSTEMTIME date{};
                FILETIME retry{}, now{};
                if (WinHttpTimeToSystemTime(retryAfter, &date) &&
                    SystemTimeToFileTime(&date, &retry)) {
                    GetSystemTimeAsFileTime(&now);
                    const ULONGLONG retryTime = (ULONGLONG{retry.dwHighDateTime} << 32) | retry.dwLowDateTime;
                    const ULONGLONG currentTime = (ULONGLONG{now.dwHighDateTime} << 32) | now.dwLowDateTime;
                    if (retryTime > currentTime) {
                        seconds = static_cast<long>(std::min<ULONGLONG>(
                            (retryTime - currentTime + 9999999) / 10000000, 3600));
                    }
                }
            }
        }
        const auto until = Clock::now() + std::chrono::seconds(std::clamp(seconds, 1L, 3600L));
        std::lock_guard lock(mutex);
        retryAt = std::max(retryAt, until);
    }
};

inline Provider dex{L"api.dexscreener.com"};
inline Provider gecko{L"api.geckoterminal.com"};
inline Provider coinbase{L"api.coinbase.com"};
inline Provider kraken{L"api.kraken.com"};
inline Provider coingecko{L"api.coingecko.com"};

struct Event {
    HANDLE value = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    ~Event() {
        if (value) CloseHandle(value);
    }
};

struct Transfer {
    const HINTERNET request;
    Event completed;
    Event closed;
    std::atomic<DWORD> status{};
    std::atomic<DWORD> bytes{};
    char buffer[8192];
    bool attached = false;

    explicit Transfer(HINTERNET handle) : request(handle) {}
    ~Transfer() {
        if (request) WinHttpCloseHandle(request);
        // WinHTTP can still access the buffer and context until its final callback.
        if (attached) WaitForSingleObject(closed.value, INFINITE);
    }

    static void CALLBACK notify(HINTERNET, DWORD_PTR context, DWORD event, void*, DWORD length) {
        if (!context) return;
        auto& self = *reinterpret_cast<Transfer*>(context);
        if (event == WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING) {
            SetEvent(self.closed.value);
        } else {
            self.bytes.store(length);
            self.status.store(event);
            SetEvent(self.completed.value);
        }
    }

    bool attach() {
        if (!request || !completed.value || !closed.value) return false;
        auto context = reinterpret_cast<DWORD_PTR>(this);
        if (!WinHttpSetOption(request, WINHTTP_OPTION_CONTEXT_VALUE, &context, sizeof(context))) {
            return false;
        }
        attached = WinHttpSetStatusCallback(request, notify,
            WINHTTP_CALLBACK_FLAG_ALL_COMPLETIONS | WINHTTP_CALLBACK_FLAG_HANDLES, 0)
            != WINHTTP_INVALID_STATUS_CALLBACK;
        return attached;
    }

    bool wait(bool started, DWORD expected, const NetworkOperation& operation,
              Clock::time_point deadline) const {
        if (!started && GetLastError() != ERROR_IO_PENDING) return false;
        while (operation.active() && Clock::now() < deadline) {
            const auto result = WaitForSingleObject(completed.value, 25);
            if (result == WAIT_OBJECT_0) return operation.active() && status.load() == expected;
            if (result != WAIT_TIMEOUT) return false;
        }
        return false;
    }
};

inline std::string download(Provider& provider, const std::wstring& path,
                            const NetworkOperation& operation, const wchar_t* headers,
                            std::size_t limit, std::wstring* redirect = nullptr) {
    if (!operation.active() || !provider.ready()) return {};
    PD_DEV_ONLY(dev::HttpTrace trace{provider.host};)
    static const HttpHandle session{
        WinHttpOpen(L"PumpDump/1.0", WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                    WINHTTP_NO_PROXY_NAME, WINHTTP_NO_PROXY_BYPASS, WINHTTP_FLAG_ASYNC)
    };
    if (!session) return {};

    const HttpHandle connection{WinHttpConnect(session.value, provider.host,
                                               INTERNET_DEFAULT_HTTPS_PORT, 0)};
    if (!connection) return {};
    Transfer transfer{
        WinHttpOpenRequest(connection.value, L"GET", path.c_str(), nullptr,
                           WINHTTP_NO_REFERER, WINHTTP_DEFAULT_ACCEPT_TYPES,
                           WINHTTP_FLAG_SECURE)
    };
    const auto request = transfer.request;
    if (!transfer.attach() || !WinHttpSetTimeouts(request, 1500, 2500, 2000, 2500)) return {};

    DWORD redirects = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
    if (!WinHttpSetOption(request, WINHTTP_OPTION_REDIRECT_POLICY, &redirects, sizeof(redirects)) ||
        !operation.active()) return {};
    const auto deadline = Clock::now() + std::chrono::seconds(5);
    if (!transfer.wait(WinHttpSendRequest(request, headers, DWORD(-1), WINHTTP_NO_REQUEST_DATA,
                                         0, 0, reinterpret_cast<DWORD_PTR>(&transfer)),
                       WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE, operation, deadline) ||
        !transfer.wait(WinHttpReceiveResponse(request, nullptr),
                       WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE, operation, deadline)) return {};

    DWORD status = 0, statusSize = sizeof(status);
    if (!WinHttpQueryHeaders(request, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                             WINHTTP_HEADER_NAME_BY_INDEX, &status, &statusSize,
                             WINHTTP_NO_HEADER_INDEX)) return {};
    PD_DEV_ONLY(trace.status=status;)
    if (status == 429) provider.throttle(request);
    if (redirect && status >= 300 && status < 400) {
        wchar_t target[512]{};
        DWORD size = sizeof(target);
        if (WinHttpQueryHeaders(request, WINHTTP_QUERY_LOCATION, WINHTTP_HEADER_NAME_BY_INDEX,
                                target, &size, WINHTTP_NO_HEADER_INDEX)) *redirect = target;
    }
    if (status != 200) return {};

    std::string body;
    while (operation.active()) {
        if (!transfer.wait(WinHttpReadData(request, transfer.buffer, sizeof(transfer.buffer), nullptr),
                           WINHTTP_CALLBACK_STATUS_READ_COMPLETE, operation, deadline)) return {};
        const auto received = transfer.bytes.load();
        if (received == 0) {
            PD_DEV_ONLY(trace.complete=true;trace.bytes=body.size();)
            return body;
        }
        if (body.size() + received > limit) return {};
        body.append(transfer.buffer, received);
    }
    return {};
}

inline Json get(Provider& provider, const std::wstring& path, const NetworkOperation& operation) {
    const auto body = download(provider, path, operation, L"Accept: application/json\r\n",
                               2 * 1024 * 1024);
    if (body.empty() || !operation.active()) return {};
    return Json::parse(body, nullptr, false);
}

inline const Json& field(const Json& item, const char* key) {
    static const Json missing;
    if (!item.is_object()) return missing;
    const auto found = item.find(key);
    return found == item.end() ? missing : *found;
}

inline std::string str(const Json& item) {
    return item.is_string() ? item.get<std::string>() : std::string{};
}

inline double number(const Json& item) {
    double value = 0;
    if (item.is_number()) {
        value = item.get<double>();
    } else if (item.is_string()) {
        const auto& text = item.get_ref<const std::string&>();
        const auto end = text.data() + text.size();
        const auto result = std::from_chars(text.data(), end, value);
        if (result.ec != std::errc{} || result.ptr != end) return 0;
    }
    return std::isfinite(value) ? value : 0;
}

inline bool validMint(std::string_view mint) {
    constexpr std::string_view base58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
    return mint.size() >= 32 && mint.size() <= 44 &&
           mint.find_first_not_of(base58) == std::string_view::npos;
}

inline Coin dexCoin(const Json& pair) {
    if (str(field(pair, "chainId")) != "solana") return {};
    const auto& token = field(pair, "baseToken");
    auto mint = str(field(token, "address"));
    const auto price = number(field(pair, "priceUsd"));
    if (!validMint(mint) || price <= 0) return {};
    return {std::move(mint), str(field(token, "symbol")), str(field(token, "name")),
            price, number(field(pair, "marketCap")),
            number(field(field(pair, "priceChange"), "h24")),
            number(field(field(pair, "liquidity"), "usd"))};
}

inline void upsert(std::vector<Coin>& coins, Coin coin) {
    if (coin.mint.empty()) return;
    const auto found = std::find_if(coins.begin(), coins.end(), [&](const Coin& current) {
        return current.mint == coin.mint;
    });
    if (found == coins.end()) {
        coins.push_back(std::move(coin));
    } else if (coin.liquidity > found->liquidity) {
        *found = std::move(coin);
    }
}

inline std::vector<Coin> dexList(const wchar_t* path, std::string_view exchange,
                                const NetworkOperation& operation) {
    std::vector<Coin> coins;
    const auto document = get(dex, path, operation);
    const auto& pairs = field(document, "pairs");
    if (pairs.is_array()) {
        for (const auto& pair : pairs) {
            if (str(field(pair, "dexId")) != exchange) continue;
            auto coin = dexCoin(pair);
            // PumpSwap permits pools for tokens from other launchpads.
            if (exchange == "pumpswap" && !coin.mint.ends_with("pump")) continue;
            upsert(coins, std::move(coin));
        }
    }
    return coins;
}

inline std::vector<Coin> geckoPools(const std::wstring& path, const NetworkOperation& operation,
                                   std::string_view mint = {}) {
    std::vector<Coin> coins;
    const auto document = get(gecko, path + L"?include=base_token", operation);
    const auto& pools = field(document, "data");
    const auto& tokens = field(document, "included");
    if (!pools.is_array() || !tokens.is_array()) return coins;

    for (const auto& pool : pools) {
        const auto& relationships = field(pool, "relationships");
        const auto id = str(field(field(field(relationships, "base_token"), "data"), "id"));
        const auto exchange = str(field(field(field(relationships, "dex"), "data"), "id"));
        if (exchange != "pump-fun" && exchange != "pumpswap") continue;
        const auto token = std::find_if(tokens.begin(), tokens.end(), [&](const Json& item) {
            return str(field(item, "id")) == id;
        });
        if (token == tokens.end()) continue;
        const auto& identity = field(*token, "attributes");
        auto address = str(field(identity, "address"));
        if (!validMint(address) || (!mint.empty() && address != mint) ||
            (mint.empty() && exchange == "pumpswap" && !address.ends_with("pump"))) continue;
        const auto& attributes = field(pool, "attributes");
        const auto price = number(field(attributes, "base_token_price_usd"));
        if (price <= 0) continue;
        upsert(coins, {std::move(address), str(field(identity, "symbol")), str(field(identity, "name")),
                       price, number(field(attributes, "market_cap_usd")),
                       number(field(field(attributes, "price_change_percentage"), "h24")),
                       number(field(attributes, "reserve_in_usd"))});
    }
    return coins;
}

} // namespace market_detail

inline std::vector<Coin> list() {
    using namespace market_detail;
    const NetworkOperation operation;
    auto coins = dexList(L"/latest/dex/search?q=pumpfun", "pumpfun", operation);
    auto migrated = dexList(L"/latest/dex/search?q=pumpswap", "pumpswap", operation);

    if (coins.empty()) coins = geckoPools(L"/api/v2/networks/solana/dexes/pump-fun/pools", operation);
    if (migrated.empty()) migrated = geckoPools(L"/api/v2/networks/solana/dexes/pumpswap/pools", operation);
    if (!operation.active()) return {};
    for (auto& coin : migrated) upsert(coins, std::move(coin));
    std::stable_sort(coins.begin(), coins.end(), [](const Coin& a, const Coin& b) {
        return a.cap > b.cap;
    });
    if (!operation.active()) return {};
    return coins;
}

inline Coin quote(const std::string& mint) {
    using namespace market_detail;
    const NetworkOperation operation;
    if (!validMint(mint)) return {};

    const std::wstring address(mint.begin(), mint.end());
    const auto pairs = get(dex, L"/tokens/v1/solana/" + address, operation);
    Coin best;
    bool bestIsPump = false;
    if (pairs.is_array()) {
        for (const auto& pair : pairs) {
            auto coin = dexCoin(pair);
            if (coin.mint != mint) continue;
            const auto exchange = str(field(pair, "dexId"));
            const bool isPump = exchange == "pumpfun" || exchange == "pumpswap";
            if (best.mint.empty() || (isPump && !bestIsPump) ||
                (isPump == bestIsPump && coin.liquidity > best.liquidity)) {
                best = std::move(coin);
                bestIsPump = isPump;
            }
        }
    }
    if (!operation.active()) return {};
    if (best.liquidity > 0) return best;
    auto fallback = geckoPools(L"/api/v2/networks/solana/tokens/" + address + L"/pools", operation, mint);
    if (!operation.active()) return {};
    return fallback.empty() ? best : std::move(fallback.front());
}

inline double solUsd() {
    using namespace market_detail;
    const NetworkOperation operation;
    const auto spot = get(coinbase, L"/v2/prices/SOL-USD/spot", operation);
    auto price = number(field(field(spot, "data"), "amount"));
    if (price > 0) return operation.active() ? price : 0;

    const auto ticker = get(kraken, L"/0/public/Ticker?pair=SOLUSD", operation);
    const auto& closing = field(field(field(ticker, "result"), "SOLUSD"), "c");
    if (closing.is_array() && !closing.empty()) {
        price = number(closing.front());
        if (price > 0) return operation.active() ? price : 0;
    }

    const auto simple = get(coingecko, L"/api/v3/simple/price?ids=solana&vs_currencies=usd", operation);
    price = number(field(field(simple, "solana"), "usd"));
    return price > 0 && operation.active() ? price : 0;
}

} // namespace pd
