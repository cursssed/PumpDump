#include "market.hpp"

#include <algorithm>
#include <iostream>

int main() {
    const auto listed = pd::list();
    const auto deepest = std::max_element(listed.begin(), listed.end(),
        [](const pd::Coin& a, const pd::Coin& b) { return a.liquidity < b.liquidity; });
    if (deepest == listed.end() || deepest->liquidity <= 0) {
        std::cerr << "The market list has no token with reported liquidity.\n";
        return 1;
    }

    const auto focused = pd::quote(deepest->mint);
    const auto spot = pd::solUsd();
    const auto invalid = pd::quote("invalid/mint");
    std::cout << "Tokens: " << listed.size() << "\n"
              << focused.symbol << " price: $" << focused.price
              << ", market cap: $" << focused.cap
              << ", 24h change: " << focused.change
              << "%, liquidity: $" << focused.liquidity << "\n"
              << "SOL/USD: $" << spot << "\n";

    if (focused.mint != deepest->mint || focused.price <= 0 || focused.liquidity <= 0 ||
        spot <= 0 || !invalid.mint.empty()) {
        std::cerr << "A live quote or invalid-mint check failed.\n";
        return 1;
    }
}
