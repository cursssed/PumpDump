#include <windows.h>
#include <array>
#include "view.hpp"
#include <cassert>
using namespace pd;
int main(){
    ULONG_PTR cookie; GdiplusStartupInput input;
    assert(GdiplusStartup(&cookie,&input,nullptr)==Ok);
    App a;
    auto& f=a.feed;
    a.file="build/fixture.json";
    f.rate=100;f.rateAt=f.listAt=now();
    for(auto s:{"Mint Club","Night Ferry","Mango","Echo Park","Disco Shrimp"}){
        Coin c{S(s)+"111111111111111111111111pump",S(s).substr(0,4),s,.000134,134000,12.4,50000};
        if(f.rows.size()%2)c.change=-32.7;
        f.rows.push_back(c);f.record(c,now());
    }
    Bitmap sheet(1080,720);
    auto screen=[&](int i){
        Bitmap frame(360,720);
        {Graphics g(&frame);View{g}.draw(a);}
        Graphics out(&sheet);out.DrawImage(&frame,360*i,0,360,720);
    };
    screen(0);
    a.key(VK_LEFT);assert(a.tab==2);
    screen(2);
    a.key(VK_RETURN);assert(a.wallet.sol==2.5);
    a.key(VK_RIGHT);a.key(VK_RETURN);assert(a.detail&&!f.order);
    auto c=f.rows.front();
    for(double p:{1.,1.1,.9,.95,1.3,1.2,1.3,1.1,1.5,2.1,2.5,2.,4.,5.,3.,1.7,1.3,1.4}){
        c.price=.0001*p;f.record(c,now());
    }
    screen(1);
    CLSID png={0x557cf406,0x1a04,0x11d3,{0x9a,0x73,0,0,0xf8,0x1e,0xf3,0x2e}};
    assert(sheet.Save(L"build/preview.png",&png,nullptr)==Ok);
    a.key(VK_RETURN);assert(f.order);
    auto execute=[&]{f.result=std::make_pair(*f.order,c);f.order.reset();a.finish();};
    execute();assert(a.wallet.positions.size()==1);
    a.key(VK_BACK);a.key(VK_RIGHT);a.key(VK_RETURN);
    assert(a.detail&&!a.buy);
    a.key(VK_DOWN);a.key(VK_DOWN);a.key(VK_RETURN);
    assert(f.order&&f.order->fraction==1);
    c.price*=.01;execute();
    assert(a.wallet.positions.empty()&&a.wallet.sol<2);
    App b;b.load(a.file);assert(!b.locked&&b.wallet.sol==a.wallet.sol);
    f.rateAt=now()-160000;a.key(VK_RETURN);assert(!f.order);
    puts("Rendering, keys, delayed dump, save/reload and expiry passed");
}
