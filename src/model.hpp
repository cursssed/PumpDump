#pragma once
#include "market.hpp"
#include "ledger.hpp"
#include <mutex>
#include <array>
#include <deque>
#include <thread>
#include <filesystem>
#include <fstream>
#include <optional>
#include <algorithm>

namespace pd {
using Ms = unsigned long long;
inline Ms now(){return GetTickCount64();}
struct Order {
    std::string mint, symbol;
    bool buy;
    double fraction, reference;
    Ms time;
};
struct Feed {
    std::mutex lock;
    bool active=false, busy=false;
    std::string focus;
    std::vector<Coin> rows;
    std::map<std::string,Coin> latest;
    std::map<std::string,std::deque<double>> history;
    std::map<std::string,Ms> stamps;
    double rate=0;
    Ms rateAt=0, listAt=0;
    std::optional<Order> order;
    std::optional<std::pair<Order,Coin>> result;

    void record(const Coin& c,Ms t){
        if(c.mint.empty() || !(c.price>0) || !std::isfinite(c.price))return;
        latest[c.mint]=c;
        stamps[c.mint]=t;
        auto& h=history[c.mint];
        h.push_back(c.price);
        if(h.size()>100)h.pop_front();
        for(auto& row:rows)if(row.mint==c.mint)row=c;
    }
    void run(){
        Ms nextRate=0,nextList=0,nextFocus=0,nextRequest=0;
        std::string last;
        for(;;){
            Sleep(90);
            std::unique_lock guard(lock);
            Ms t=now();
            if((!active&&!order)||t<nextRequest)continue;
            if(last!=focus){last=focus;nextFocus=0;}
            bool fill=order.has_value();
            if(fill && t<order->time+1500)continue;
            bool fx=t>=nextRate;
            bool detail=fill||(!fx&&!focus.empty()&&t>=nextFocus);
            if(!detail&&!fx&&(t<nextList||!focus.empty()))continue;
            std::string id=fill?order->mint:focus;
            busy=true;
            guard.unlock();
            Coin c{};
            double r=0;
            std::vector<Coin> data;
            try {
                if(detail)c=quote(id);
                else if(fx)r=solUsd();
                else data=list();
            }catch(...){}
            guard.lock();
            Ms end=now();
            busy=false;
            nextRequest=end+400;
            if(detail){
                nextFocus=end+3000;
                if(c.mint==id)record(c,end);
                if(fill){result=std::make_pair(*order,c);order.reset();}
            }else if(fx){
                if(std::isfinite(r)&&r>0){rate=r;rateAt=end;}
                nextRate=end+(r>0?60000:15000);
            }else{
                nextList=end+(focus.empty()?45000:120000);
                if(!data.empty()){
                    rows=std::move(data);
                    for(auto& item:rows)record(item,end);
                    listAt=end;
                    if(latest.size()>512){
                        for(auto i=latest.begin();i!=latest.end();){
                            if(i->first!=focus&&end-stamps[i->first]>600000){
                                history.erase(i->first);stamps.erase(i->first);i=latest.erase(i);
                            }else ++i;
                        }
                    }
                }
            }
        }
    }
};
struct App {
    Feed feed;
    Ledger wallet;
    std::filesystem::path file;
    bool locked=false,detail=false,buy=true;
    int tab=0,index=0,size=1;
    std::string notice;
    Ms until=0;
    double fraction()const{return std::array<double,4>{.1,.25,.5,1.}[size];}
    bool fresh()const{return feed.rate>0&&now()-feed.rateAt<150000;}
    void say(std::string s){notice=std::move(s);until=now()+5500;}
    void load(std::filesystem::path path){
        file=path;
        std::error_code ec;
        if(std::filesystem::exists(file,ec)){
            if(std::filesystem::file_size(file,ec)>4*1024*1024||ec){locked=true;return;}
            std::ifstream in(file,std::ios::binary);
            std::string data((std::istreambuf_iterator<char>(in)),{});
            locked=!in||!wallet.restore(data);
        }else locked=bool(ec);
    }
    bool commit(const Ledger& candidate){
        auto temp=file;temp+=L".tmp";
        std::ofstream out(temp,std::ios::binary|std::ios::trunc);
        out<<candidate.serialize();out.close();
        if(!out||!MoveFileExW(temp.c_str(),file.c_str(),MOVEFILE_REPLACE_EXISTING|MOVEFILE_WRITE_THROUGH)){
            say("Save failed - cancelled");return false;
        }
        wallet=candidate;return true;
    }
    void finish(){
        if(!feed.result)return;
        auto [o,c]=*feed.result;
        feed.result.reset();
        Ledger candidate=wallet;
        if(locked||!fresh()||now()-o.time>15000||c.mint!=o.mint||!(c.price>0)){
            say("Quote expired - cancelled");return;
        }
        if(!candidate.trade(o.buy,o.mint,o.symbol,o.fraction,c.price,c.liquidity,feed.rate)){
            say("No fill - check liquidity");return;
        }
        if(commit(candidate)){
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
    void key(int k){
        if(k==VK_BACK||k==VK_ESCAPE){
            if(detail){detail=false;feed.focus.clear();}
            else feed.active=false;
            return;
        }
        int x=(k==VK_RIGHT)-(k==VK_LEFT),y=(k==VK_DOWN)-(k==VK_UP);
        if(!detail&&tab!=2){
            auto rows=items();
            index=std::clamp(index+y,0,std::max(0,int(rows.size())-1));
            if(k==VK_RETURN&&!rows.empty()){
                auto c=rows[index];
                feed.focus=c.mint;detail=true;buy=tab==0;
                if(!feed.latest.count(c.mint))feed.latest[c.mint]=c;
                return;
            }
        }
        if(!detail&&x){tab=(tab+3+x)%3;index=0;buy=true;return;}
        if(!detail&&tab!=2)return;
        if(detail&&x)buy=!buy;
        if(!detail&&tab==2&&y){
            int slot=((buy?0:4)+size+y+8)%8;buy=slot<4;size=slot%4;
        }else size=(size+y+4)%4;
        if(k!=VK_RETURN||feed.order||feed.result||locked)return;
        if(!fresh()){say("Waiting for SOL/USD");return;}
        if(!detail){
            Ledger next=wallet;
            if(!next.exchange(buy,fraction(),feed.rate))say("Insufficient balance");
            else if(commit(next))say(buy?"Converted to SOL":"Converted to USD");
            return;
        }
        auto& c=feed.latest.at(feed.focus);
        if(!(c.price>0)||now()-feed.stamps[c.mint]>20000){say("Waiting for fresh price");return;}
        if(buy?wallet.sol<=0:!wallet.positions.count(c.mint)){say(buy?"Get SOL in Swap first":"No position");return;}
        feed.order=Order{c.mint,c.symbol,buy,fraction(),c.price,now()};
    }
};
}
