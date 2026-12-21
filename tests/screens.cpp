#include <windows.h>
#include <array>
#include "view.hpp"
#include <cassert>
using namespace pd;
int main(int argc,char**){
    ULONG_PTR cookie; GdiplusStartupInput input;
    assert(GdiplusStartup(&cookie,&input,nullptr)==Ok);
    App a;
    auto& f=a.feed;
    a.file="build/fixture.json";
    a.visible(true);
    Bitmap sheet(1080,720),extra(1080,720);
    auto screen=[&](Bitmap& page,int i){
        Bitmap frame(360,720);
        {Graphics g(&frame);View{g}.draw(a);}
        Graphics out(&page);out.DrawImage(&frame,360*i,0,360,720);
    };
    screen(extra,0);
    f.listFailed=f.rateFailed=true;f.retryAt=now()+15000;
    screen(extra,1);
    a.key(VK_LEFT);
    for(int i=0;i<3;i++)a.key(VK_DOWN);
    a.key(VK_RETURN);assert(a.wallet.sol==0);
    a.key(VK_RIGHT);
    f.listFailed=f.rateFailed=false;
    f.rate=100;f.rateAt=f.listAt=now();
    if(argc>1){
        f.rows=list();
        assert(f.rows.size()>=5);
        for(auto& c:f.rows)f.record(c,now());
        for(int i=0;i<5;i++){
            auto& c=f.rows[i];
            f.icons[c.mint]=fetchIcon(c.mint);
            printf("Icon %d: %zu bytes\n",i,f.icons[c.mint].size());
        }
    }else for(auto s:{"Mint Club","Night Ferry","Mango","Echo Park","Disco Shrimp"}){
        Coin c{S(s)+"111111111111111111111111pump",S(s).substr(0,4),s,.000134,134000,12.4,50000};
        if(f.rows.size()%2)c.change=-32.7;
        f.rows.push_back(c);f.record(c,now());
    }
    screen(sheet,0);
    assert(f.wanted.size()==5);
    a.key(VK_LEFT);assert(a.tab==2);
    a.key(VK_RETURN);assert(a.presets);
    a.key(VK_DOWN);a.key(VK_RETURN);assert(a.amount()==.25);
    screen(extra,2);assert(f.wanted.empty()&&f.icons.empty());
    a.key(VK_UP);a.key(VK_RETURN);
    for(int i=0;i<3;i++)a.key(VK_DOWN);
    a.until=0;
    screen(sheet,2);
    a.key(VK_RETURN);assert(a.wallet.sol==2.5);
    a.key(VK_RIGHT);a.key(VK_RETURN);assert(a.detail&&!f.order);
    auto c=f.rows.front();
    auto base=c.price;
    for(double p:{1.,1.1,.9,.95,1.3,1.2,1.3,1.1,1.5,2.1,2.5,2.,4.,5.,3.,1.7,1.3,1.4}){
        c.price=base*p;f.record(c,now());
    }
    if(argc>1)f.icons[c.mint]=fetchIcon(c.mint);
    screen(sheet,1);
    assert(f.wanted.size()==1);
    CLSID png={0x557cf406,0x1a04,0x11d3,{0x9a,0x73,0,0,0xf8,0x1e,0xf3,0x2e}};
    assert(sheet.Save(argc>1?L"build/live-preview.png":L"build/preview.png",&png,nullptr)==Ok);
    assert(extra.Save(L"build/states.png",&png,nullptr)==Ok);
    if(argc>1)return 0;
    a.key(VK_RETURN);assert(f.order);
    auto execute=[&]{f.result=std::make_pair(*f.order,c);f.order.reset();a.finish();};
    execute();assert(a.wallet.positions.size()==1&&a.wallet.sol==2.25);
    a.key(VK_BACK);a.key(VK_RIGHT);a.key(VK_RETURN);
    assert(a.detail&&!a.buy);
    a.key(VK_RETURN);
    assert(f.order&&f.order->fraction==1);
    c.price*=.01;execute();
    assert(a.wallet.positions.empty()&&a.wallet.sol<2.26);
    App b;b.load(a.file);assert(!b.locked&&b.wallet.sol==a.wallet.sol&&b.bid==a.bid);
    a.key(VK_LEFT);a.key(VK_RETURN);assert(f.order);
    f.icons[c.mint]=Pixels(9216);
    a.visible(false);assert(!f.order&&!f.active&&f.icons.empty()&&f.wanted.empty());
    a.visible(true);a.key(VK_RETURN);assert(!f.order);
    // A folder occupying the temporary file path forces a real open failure.
    App blocked;
    blocked.visible(true);
    blocked.file="build/readonly-fixture.json";
    std::filesystem::create_directories("build/readonly-fixture.json.tmp");
    blocked.feed.rate=100;blocked.feed.rateAt=now();
    blocked.key(VK_LEFT);blocked.key(VK_RETURN);blocked.key(VK_DOWN);
    blocked.key(VK_RETURN);
    assert(blocked.amount()==.25&&blocked.unsaved);
    blocked.key(VK_UP);blocked.key(VK_RETURN);blocked.key(VK_UP);blocked.key(VK_RETURN);
    assert(blocked.wallet.usd==1000&&blocked.wallet.sol==0);
    blocked.locked=true;
    blocked.key(VK_RIGHT);assert(blocked.tab==0);
    blocked.key(VK_LEFT);blocked.key(VK_RETURN);blocked.key(VK_DOWN);blocked.key(VK_RETURN);
    assert(blocked.amount()==.5&&blocked.unsaved);
    blocked.locked=false;
    blocked.file="build/recovered.json";
    blocked.key(VK_RETURN);
    App recovered;recovered.load(blocked.file);
    assert(!blocked.unsaved&&recovered.amount()==1);
    puts("Storage failure, arrow navigation and recovery passed");
    puts("Rendering, navigation, presets, offline, cancellation, cache and dump passed");
}
