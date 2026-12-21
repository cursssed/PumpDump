#pragma once

#include <cmath>
#include <map>
#include <string>
#include <utility>
#include <nlohmann/json.hpp>

namespace pd {

struct Position {
    std::string symbol;
    double units;
    double costSol;
};

struct Ledger {
    double usd = 1000;
    double sol = 0;
    std::map<std::string, Position> positions;

    bool exchange(bool buySol, double fraction, double solUsd) {
        if (!validFraction(fraction) || !positive(solUsd)) {
            return false;
        }

        double& source = buySol ? usd : sol;
        double& target = buySol ? sol : usd;
        const double spent = source * fraction;
        const double received = buySol ? spent / solUsd : spent * solUsd;
        if (!positive(spent) || source - spent >= source || !canCredit(target, received)) {
            return false;
        }

        source -= spent;
        target += received;
        return true;
    }

    bool trade(bool buy, const std::string& mint, const std::string& symbol,
               double fraction, double priceUsd, double liquidityUsd, double solUsd) {
        if (mint.empty() || !validFraction(fraction) || !positive(priceUsd)
            || !positive(liquidityUsd) || !positive(solUsd)) {
            return false;
        }

        // Quoted liquidity is the combined value of both sides of the pool.
        const double reserveUsd = liquidityUsd / 2;
        auto position = positions.find(mint);
        if (buy) {
            const double spent = sol * fraction;
            const double received = poolOutputUsd(spent * solUsd, reserveUsd) / priceUsd;
            if (symbol.empty() || !positive(spent) || !positive(received) || sol - spent >= sol) {
                return false;
            }

            if (position == positions.end()) {
                positions.emplace(mint, Position{symbol, received, spent});
            } else {
                if (!canCredit(position->second.units, received)
                    || !canCredit(position->second.costSol, spent)) {
                    return false;
                }

                position->second.units += received;
                position->second.costSol += spent;
            }

            sol -= spent;
            return true;
        }

        if (position == positions.end()) {
            return false;
        }

        const double units = position->second.units * fraction;
        const double remaining = position->second.units - units;
        const double received = poolOutputUsd(units * priceUsd, reserveUsd) / solUsd;
        if (!positive(units) || remaining >= position->second.units || !canCredit(sol, received)) {
            return false;
        }

        if (remaining == 0) {
            positions.erase(position);
        } else {
            position->second.costSol *= remaining / position->second.units;
            position->second.units = remaining;
        }

        sol += received;
        return true;
    }

    std::string serialize() const {
        nlohmann::json holdings = nlohmann::json::object();
        for (const auto& [mint, position] : positions) {
            holdings[mint] = {
                {"symbol", position.symbol},
                {"units", position.units},
                {"costSol", position.costSol},
            };
        }

        return nlohmann::json{
            {"usd", usd},
            {"sol", sol},
            {"positions", std::move(holdings)},
        }.dump();
    }

    bool restore(const std::string& serialized) {
        try {
            const auto data = nlohmann::json::parse(serialized);
            Ledger loaded;
            if (!readNumber(data.at("usd"), loaded.usd) || !readNumber(data.at("sol"), loaded.sol)) {
                return false;
            }

            const auto& holdings = data.at("positions");
            if (!holdings.is_object()) {
                return false;
            }

            for (const auto& [mint, value] : holdings.items()) {
                Position position{value.at("symbol").get<std::string>(), 0, 0};
                if (mint.empty() || position.symbol.empty()
                    || !readNumber(value.at("units"), position.units) || position.units == 0
                    || !readNumber(value.at("costSol"), position.costSol)) {
                    return false;
                }

                loaded.positions.emplace(mint, std::move(position));
            }

            *this = std::move(loaded);
            return true;
        } catch (const nlohmann::json::exception&) {
            return false;
        }
    }

private:
    static bool positive(double value) {
        return std::isfinite(value) && value > 0;
    }

    static bool validFraction(double fraction) {
        return positive(fraction) && fraction <= 1;
    }

    static bool canCredit(double balance, double amount) {
        const double total = balance + amount;
        return positive(amount) && std::isfinite(total) && total > balance;
    }

    static bool readNumber(const nlohmann::json& value, double& destination) {
        if (!value.is_number()) {
            return false;
        }

        destination = value.get<double>();
        return std::isfinite(destination) && destination >= 0;
    }

    static double poolOutputUsd(double inputUsd, double reserveUsd) {
        if (!positive(inputUsd) || !positive(reserveUsd)) {
            return 0;
        }

        constexpr double feeMultiplier = 0.997;
        const double netInput = inputUsd * feeMultiplier;
        // Use the smaller value as the numerator to avoid overflow in the ratio.
        if (netInput <= reserveUsd) {
            return netInput / (1 + netInput / reserveUsd);
        }

        return reserveUsd / (1 + reserveUsd / netInput);
    }
};

} // namespace pd
