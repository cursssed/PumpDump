#include "icons.hpp"

#include <iostream>

int main() {
    const std::string mint = "6mfa9HkjJAKo3nBWhyffauGRXw5G1ayAVfyerL96pump";
    pd::NetworkGate network;
    pd::gate = &network;
    if (!pd::fetchIcon(mint).empty() || !pd::list().empty() ||
        !pd::quote(mint).mint.empty() || pd::solUsd() != 0) {
        std::cerr << "A disabled network returned data.\n";
        return 1;
    }

    network.enable(true);
    const pd::market_detail::NetworkOperation old;
    network.enable(false);
    network.enable(true);
    if (old.active() || !pd::fetchIcon("invalid/mint").empty()) {
        std::cerr << "A cancelled operation or invalid mint was accepted.\n";
        return 1;
    }

    const auto pixels = pd::fetchIcon(mint);
    if (pixels.size() != 48 * 48 * 4) {
        std::cerr << "The CDN did not supply a decodable token icon.\n";
        return 1;
    }
    bool colored = false;
    for (std::size_t i = 0; i < pixels.size(); i += 4) {
        const auto color = std::max({pixels[i], pixels[i + 1], pixels[i + 2]});
        if (color > pixels[i + 3]) {
            std::cerr << "The decoded pixels are not premultiplied.\n";
            return 1;
        }
        colored |= color != 0;
    }

    pd::gate = nullptr;
    std::cout << "Decoded a live 48x48 premultiplied BGRA token icon.\n";
    return colored ? 0 : 1;
}
