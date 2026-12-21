#ifdef NDEBUG
#undef NDEBUG
#endif

#include "../src/ledger.hpp"

#include <cassert>
#include <cmath>
#include <limits>

int main() {
    pd::Ledger ledger;
    assert(ledger.usd == 1000);
    assert(!ledger.exchange(false, 1, 100));
    assert(!ledger.exchange(true, 1.01, 100));
    assert(ledger.exchange(true, 0.5, 100));
    assert(ledger.usd == 500 && ledger.sol == 5);

    assert(!ledger.trade(true, "mint", "COIN", 1, 2, 0, 100));
    assert(!ledger.trade(true, "mint", "COIN", 1, std::numeric_limits<double>::infinity(), 10000, 100));
    assert(ledger.trade(true, "mint", "COIN", 0.5, 2, 10000, 100));
    assert(ledger.sol == 2.5);
    const auto position = ledger.positions.at("mint");
    const double netInput = 250 * 0.997;
    const double expectedUnits = netInput / (1 + netInput / 5000) / 2;
    assert(std::abs(position.units - expectedUnits) < 1e-10);
    assert(position.costSol == 2.5);

    assert(ledger.trade(false, "mint", "COIN", 0.5, 2, 10000, 100));
    assert(ledger.positions.at("mint").units == position.units / 2);
    assert(ledger.positions.at("mint").costSol == position.costSol / 2);
    assert(ledger.sol > 2.5 && ledger.sol < 3.75);

    pd::Ledger restored;
    const auto snapshot = ledger.serialize();
    assert(restored.restore(snapshot));
    assert(restored.serialize() == snapshot);
    assert(!restored.restore("invalid JSON"));
    assert(!restored.restore(R"({"usd":4,"sol":0,"positions":{"bad":{"symbol":"BAD","units":-2,"costSol":0}}})"));
    assert(!restored.restore(R"({"usd":true,"sol":0,"positions":{}})"));
    assert(restored.serialize() == snapshot);

    assert(restored.trade(false, "mint", "COIN", 1, 2, 10000, 100));
    assert(restored.positions.empty());
    assert(!restored.trade(false, "mint", "COIN", 1, 2, 10000, 100));
    assert(restored.exchange(false, 1, 100));
    assert(restored.sol == 0 && restored.usd > 500 && restored.usd < 1000);
}
