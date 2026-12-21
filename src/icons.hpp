#pragma once

#include "market.hpp"

#include <objbase.h>
#include <wincodec.h>

#ifdef _MSC_VER
#pragma comment(lib, "ole32.lib")
#pragma comment(lib, "windowscodecs.lib")
#pragma comment(lib, "uuid.lib")
#endif

namespace pd {

using Pixels = std::vector<unsigned char>;

namespace icon_detail {

inline constexpr UINT side = 48;
inline constexpr UINT maxDimension = 2048;
inline constexpr std::size_t maxBytes = 256 * 1024;
inline market_detail::Provider cdn{L"cdn.dexscreener.com"};

struct Apartment {
    HRESULT result = CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    ~Apartment() {
        if (SUCCEEDED(result)) CoUninitialize();
    }
};

template<class T>
struct ComPtr {
    T* value = nullptr;
    ~ComPtr() {
        if (value) value->Release();
    }
    T* operator->() const { return value; }
};

inline Pixels decode(std::string& encoded) {
    const std::string_view bytes = encoded;
    const bool png = bytes.starts_with("\x89PNG\r\n\x1A\n");
    const bool jpeg = bytes.starts_with("\xFF\xD8\xFF");
    const bool webp = bytes.size() >= 12 && bytes.starts_with("RIFF") &&
                      bytes.substr(8, 4) == "WEBP";
    if ((!png && !jpeg && !webp) || bytes.size() > maxBytes) return {};

    const Apartment apartment;
    if (FAILED(apartment.result) && apartment.result != RPC_E_CHANGED_MODE) return {};

    ComPtr<IWICImagingFactory> factory;
    ComPtr<IWICStream> stream;
    ComPtr<IWICBitmapDecoder> decoder;
    ComPtr<IWICBitmapFrameDecode> frame;
    if (FAILED(CoCreateInstance(CLSID_WICImagingFactory, nullptr, CLSCTX_INPROC_SERVER,
                                IID_PPV_ARGS(&factory.value))) ||
        FAILED(factory->CreateStream(&stream.value)) ||
        FAILED(stream->InitializeFromMemory(reinterpret_cast<BYTE*>(encoded.data()),
                                            static_cast<DWORD>(encoded.size()))) ||
        FAILED(factory->CreateDecoderFromStream(stream.value, nullptr, WICDecodeMetadataCacheOnDemand,
                                                &decoder.value)) ||
        FAILED(decoder->GetFrame(0, &frame.value))) return {};

    UINT width = 0, height = 0;
    if (FAILED(frame->GetSize(&width, &height)) || width == 0 || height == 0 ||
        width > maxDimension || height > maxDimension) return {};

    const auto longest = std::max(width, height);
    const auto targetWidth = std::max(1u, (width * side + longest / 2) / longest);
    const auto targetHeight = std::max(1u, (height * side + longest / 2) / longest);
    ComPtr<IWICFormatConverter> converter;
    ComPtr<IWICBitmapScaler> scaler;
    if (FAILED(factory->CreateFormatConverter(&converter.value)) ||
        FAILED(converter->Initialize(frame.value, GUID_WICPixelFormat32bppPBGRA,
                                     WICBitmapDitherTypeNone, nullptr, 0, WICBitmapPaletteTypeCustom)) ||
        FAILED(factory->CreateBitmapScaler(&scaler.value)) ||
        FAILED(scaler->Initialize(converter.value, targetWidth, targetHeight,
                                  WICBitmapInterpolationModeFant))) return {};

    constexpr UINT stride = side * 4;
    Pixels pixels(stride * side);
    const auto offset = ((side - targetHeight) / 2) * stride + ((side - targetWidth) / 2) * 4;
    const auto span = (targetHeight - 1) * stride + targetWidth * 4;
    if (FAILED(scaler->CopyPixels(nullptr, stride, span, pixels.data() + offset))) return {};
    return pixels;
}

} // namespace icon_detail

inline Pixels fetchIcon(const std::string& mint) {
    const market_detail::NetworkOperation operation;
    if (!market_detail::validMint(mint)) return {};

    using namespace icon_detail;
    const std::wstring address(mint.begin(), mint.end());
    constexpr auto accept = L"Accept: image/png, image/jpeg, image/webp\r\n";
    std::wstring redirect;
    auto encoded = market_detail::download(cdn, L"/tokens/solana/" + address + L".png?format=png",
                                           operation, accept, maxBytes, &redirect);
    constexpr std::wstring_view origin = L"https://cdn.dexscreener.com";
    if (encoded.empty() && redirect.starts_with(L"https://cdn.dexscreener.com/cms/images/")) {
        const auto path = redirect.substr(origin.size());
        if (path.find_first_not_of(L"/?-_=&0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz") !=
            std::wstring::npos) return {};
        encoded = market_detail::download(cdn, path, operation, accept, maxBytes);
    }
    if (encoded.empty() || !operation.active()) return {};

    auto pixels = decode(encoded);
    return operation.active() ? std::move(pixels) : Pixels{};
}

} // namespace pd
