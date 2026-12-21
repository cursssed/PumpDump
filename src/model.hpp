#pragma once
#include "feed.hpp"
#include "ledger.hpp"
#include <array>
#include <filesystem>
#include <fstream>
namespace pd {
struct App {
    Feed feed;
    Ledger wallet;
    std::filesystem::path file;
    bool locked=false,detail=false,buy=true;
    int tab=0,index=0,size=1,profileRow=0;
    bool presets=false, deposit=true, unsaved=false;
    int bid=2,ask=3;
    static constexpr std::array<double,9> sizes{.01,.05,.1,.25,.5,1,2,5,10};
    static constexpr std::array<int,4> percents{10,25,50,100};
    double amount()const{return sizes[bid];}
    std::string notice;
    Ms until=0;
    double fraction()const{return std::array<double,4>{.1,.25,.5,1.}[size];}
    bool fresh()const{return feed.active&&!feed.rateFailed&&feed.rate>0&&now()-feed.rateAt<150000;}
    void say(std::string s){notice=std::move(s);until=now()+5500;}
    void load(std::filesystem::path path){
        file=path;
        std::error_code ec;
        if(std::filesystem::exists(file,ec)){
            if(std::filesystem::file_size(file,ec)>4*1024*1024||ec){locked=true;return;}
            std::ifstream in(file,std::ios::binary);
            std::string data((std::istreambuf_iterator<char>(in)),{});
            locked=!in||!wallet.restore(data);
            if(!locked){
                auto json=nlohmann::json::parse(data);
                auto read=[&](const char* k,int max,int def){
                    return json[k].is_number_integer()&&json[k]>=0&&json[k]<max?json[k].get<int>():def;
                };
                bid=read("quickBuy",sizes.size(),bid);ask=read("quickSell",percents.size(),ask);
            }
        }else locked=bool(ec);
    }
    bool commit(const Ledger& candidate,bool settings=false){
        PD_DEV_ONLY(auto started=dev::Clock::now();)
        auto fail=[&](const char* stage,unsigned code){
            (void)stage;(void)code;
            PD_LOG("save.failed kind=%s stage=%s error=%u ms=%.2f",settings?"preset":"wallet",stage,code,dev::ms(started));
            if(settings)unsaved=true;
            say(settings?"Settings kept in memory":"Save failed - cancelled");
            return false;
        };
        if(locked||file.empty())return fail("unavailable",0);
        auto temp=file;temp+=L".tmp";
        std::ofstream out(temp,std::ios::binary|std::ios::trunc);
        auto json=nlohmann::json::parse(candidate.serialize());
        json["quickBuy"]=bid;json["quickSell"]=ask;
        if(!out)return fail("open_errno",errno);
        auto bytes=json.dump();
        out<<bytes;out.close();
        if(!out)return fail("write_errno",errno);
        {
            std::ifstream check(temp,std::ios::binary);
            std::string readback((std::istreambuf_iterator<char>(check)),{});
            if(!check||readback!=bytes)return fail("verify",0);
        }
        if(!MoveFileExW(temp.c_str(),file.c_str(),MOVEFILE_REPLACE_EXISTING|MOVEFILE_WRITE_THROUGH))
            return fail("replace_win32",GetLastError());
        PD_LOG("save.ok kind=%s ms=%.2f",settings?"preset":"wallet",dev::ms(started));
        unsaved=false;
        if(!settings)wallet=candidate;
        return true;
    }
    void finish(){
        if(!feed.result)return;
        auto [o,c]=*feed.result;
        feed.result.reset();
        PD_LOG("order.response age_ms=%llu",now()-o.time);
        Ledger candidate=wallet;
        if(locked||!fresh()||now()-o.time>15000||c.mint!=o.mint||!(c.price>0)){
            say("Quote expired - cancelled");return;
        }
        if(!candidate.trade(o.buy,o.mint,o.symbol,o.fraction,c.price,c.liquidity,feed.rate)){
            say("No fill - check liquidity");return;
        }
        if(commit(candidate)){
            PD_LOG("order.filled age_ms=%llu",now()-o.time);
            double delta=c.price/o.reference-1;
            say(delta<-.15?(o.buy?"Caught the dump!":"Late exit - dumped!"):(o.buy?"Bought ":"Sold ")+o.symbol);
        }
    }
    std::vector<Coin> items(){
        if(tab==0)return feed.rows;
        std::vector<Coin> result;
        for(auto& [id,p]:wallet.positions){
            if(feed.latest.count(id))result.push_back(feed.latest.at(id));
            else result.push_back({id,p.symbol,p.symbol,0,0,0,0});
        }
        return result;
    }
    void visible(bool show){
        if(show&&!feed.active)profileRow=0;
        if(!show&&(feed.order||feed.result))say("Hidden · order cancelled");
        feed.visible(show);
    }
    void setPreset(int delta){
        if(buy)bid=(bid+delta+int(sizes.size()))%int(sizes.size());
        else ask=(ask+delta+4)%4;
        commit(wallet,true);
    }
    void key(int k){
        if(k==VK_BACK||k==VK_ESCAPE){
            if(detail){detail=false;feed.focus.clear();feed.quoteFailed=false;}
            else visible(false);
            return;
        }
        int x=(k==VK_RIGHT)-(k==VK_LEFT),y=(k==VK_DOWN)-(k==VK_UP);
        if(!detail&&x){tab=(tab+3+x)%3;index=profileRow=0;until=0;return;}
        if(!detail&&tab!=2){
            auto rows=items();
            index=std::clamp(index+y,0,std::max(0,int(rows.size())-1));
            if(k==VK_RETURN&&!rows.empty()){
                auto c=rows[index];
                feed.focus=c.mint;feed.quoteFailed=false;detail=true;buy=tab==0;until=0;
                if(!feed.latest.count(c.mint))feed.latest[c.mint]=c;
            }
            return;
        }
        if(!detail){
            int count=presets?3:4;
            profileRow=(profileRow+y+count)%count;
            if(k!=VK_RETURN)return;
            if(profileRow==0){presets=!presets;return;}
            if(presets){buy=profileRow==1;setPreset(1);return;}
            if(profileRow==1){deposit=!deposit;return;}
            if(profileRow==2){size=(size+1)%4;return;}
            if(feed.order||feed.result||locked)return;
            if(!fresh()){say("SOL/USD unavailable");return;}
            Ledger next=wallet;
            if(!next.exchange(deposit,fraction(),feed.rate))say("Insufficient balance");
            else if(commit(next))say(deposit?"Converted to SOL":"Converted to USD");
            return;
        }
        if(x)buy=!buy;
        if(y)setPreset(y);
        if(k!=VK_RETURN||feed.order||feed.result||locked)return;
        if(!fresh()){say("Waiting for SOL/USD");return;}
        auto& c=feed.latest.at(feed.focus);
        if(feed.quoteFailed||!(c.price>0)||!feed.stamps[c.mint]||now()-feed.stamps[c.mint]>20000){
            say("Waiting for fresh price");return;
        }
        if(buy?wallet.sol<amount():!wallet.positions.count(c.mint)){
            say(buy?"Get SOL in Profile":"No position");return;
        }
        double part=buy?amount()/wallet.sol:percents[ask]/100.;
        PD_LOG("order.queued side=%s",buy?"buy":"sell");
        feed.order=Order{c.mint,c.symbol,buy,part,c.price,now()};
    }
};
}
