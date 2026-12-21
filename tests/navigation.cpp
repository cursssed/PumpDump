#include "model.hpp"
#include <iostream>
int main(){
    pd::App app;
    auto& f=app.feed;
    app.file="qa-fixture.json";
    std::string cmd;
    while(std::cin>>cmd){
        if(cmd=="open")app.visible(true);
        if(cmd=="close")app.visible(false);
        if(cmd=="online"&&f.active){
            f.rate=100;f.rateAt=pd::now();f.rateFailed=false;
            f.rows={{"test","TEST","Test",1,50000,2,100000}};
            f.record(f.rows.front(),pd::now());
        }
        if(cmd=="offline")f.rateFailed=true;
        if(cmd=="fill"&&f.order){
            f.result=std::make_pair(*f.order,f.rows.front());f.order.reset();app.finish();
        }
        if(f.active)for(auto [word,key]:std::map<std::string,int>{{"r",VK_RIGHT},{"l",VK_LEFT},{"u",VK_UP},{"d",VK_DOWN},{"e",VK_RETURN},{"b",VK_BACK}})
            if(cmd==word)app.key(key);
        std::cout<<cmd<<" "<<(!f.active?"closed":app.detail?(app.buy?"Buy":"Sell"):app.tab==0?"Coins":app.tab==1?"Portfolio":app.presets?"Presets":"Wallet")
        <<" row="<<app.profileRow<<" USD="<<app.wallet.usd<<" SOL="<<app.wallet.sol<<" holdings="<<app.wallet.positions.size()
        <<" buy="<<app.amount()<<" sell%="<<app.percents[app.ask]<<" pending="<<bool(f.order)<<"\n";
    }
}
