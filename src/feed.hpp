#pragma once
#include "market.hpp"
#include "icons.hpp"
#include <condition_variable>
#include <deque>
#include <map>
#include <optional>
#include <thread>
#include <set>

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
    std::condition_variable wake;
    NetworkGate network;
    bool active=false, rateFailed=false, listFailed=false, quoteFailed=false;
    unsigned session=0;
    std::string focus;
    std::vector<Coin> rows;
    std::map<std::string,Coin> latest;
    std::map<std::string,std::deque<double>> history;
    std::map<std::string,Ms> stamps;
    double rate=0;
    Ms rateAt=0, listAt=0, retryAt=0;
    std::optional<Order> order;
    std::optional<std::pair<Order,Coin>> result;
    std::set<std::string> wanted;
    std::map<std::string,Pixels> icons;

    void visible(bool show){
        if(show==active)return;
        PD_LOG("overlay visible=%d cancel_pending=%d",int(show),int(!show&&(order||result)));
        PD_DEV_ONLY(if(!show){dev::frames.flush();dev::frames.previous={};})
        active=show;
        ++session;
        network.enable(show);
        if(!show){
            order.reset(); result.reset();
            icons.clear();wanted.clear();
            rateAt=listAt=retryAt=0;rate=0;
            stamps.clear();
            rateFailed=listFailed=quoteFailed=false;
        }
        wake.notify_all();
    }
    void requestIcons(std::set<std::string> ids){
        if(!active||ids==wanted)return;
        wanted=std::move(ids);
        std::erase_if(icons,[&](auto& i){return !wanted.contains(i.first);});
        wake.notify_all();
    }
    void images(){
        gate=&network;
        std::unique_lock guard(lock);
        for(;;){
            wake.wait(guard,[&]{return active&&wanted.size()>icons.size();});
            auto id=*std::find_if(wanted.begin(),wanted.end(),[&](auto& s){return !icons.contains(s);});
            unsigned ver=session;
            guard.unlock();
            PD_DEV_ONLY(auto started=dev::Clock::now();)
            Pixels pixels;
            try{pixels=fetchIcon(id);}catch(...){}
            guard.lock();
            PD_LOG("icon ok=%d ms=%.2f cached=%zu wanted=%zu",int(!pixels.empty()),dev::ms(started),icons.size(),wanted.size());
            if(active&&session==ver&&wanted.contains(id))icons.emplace(id,std::move(pixels));
            wake.wait_for(guard,std::chrono::milliseconds(230),[&]{return !active;});
        }
    }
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
        gate=&network;
        Ms nextRate=0,nextList=0,nextFocus=0,nextRequest=0;
        unsigned ver=0;
        std::string last;
        std::unique_lock guard(lock);
        for(;;){
            wake.wait(guard,[&]{return active;});
            if(ver!=session){
                ver=session;
                nextRate=nextList=nextFocus=nextRequest=0;
            }
            Ms t=now();
            if(last!=focus){last=focus;nextFocus=0;quoteFailed=false;}
            bool fill=order.has_value();
            bool fx=!fill&&t>=nextRate;
            bool detail=fill||(!fx&&!focus.empty()&&t>=nextFocus);
            if(t<nextRequest||(fill&&t<order->time+1500)||
               (!detail&&!fx&&(t<nextList||!focus.empty()))){
                wake.wait_for(guard,std::chrono::milliseconds(100));
                continue;
            }
            std::string id=fill?order->mint:focus;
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
            if(!active||session!=ver)continue;
            Ms end=now();
            PD_LOG("feed kind=%s ms=%llu ok=%d rows=%zu tracked=%zu",
                fill?"fill":detail?"quote":fx?"rate":"list",end-t,
                int(detail?c.mint==id:fx?r>0:!data.empty()),data.size(),latest.size());
            nextRequest=end+400;
            if(detail){
                if(id==focus){
                    quoteFailed=c.mint!=id;
                    nextFocus=end+(quoteFailed?10000:3000);
                }
                if(c.mint==id)record(c,end);
                if(fill&&order){result=std::make_pair(*order,c);order.reset();}
            }else if(fx){
                rateFailed=!(std::isfinite(r)&&r>0);
                if(!rateFailed){rate=r;rateAt=end;}
                nextRate=end+(rateFailed?15000:60000);
            }else{
                listFailed=data.empty();
                nextList=end+(listFailed?15000:45000);
                retryAt=nextList;
                if(!listFailed){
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
}
