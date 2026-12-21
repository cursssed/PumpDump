#pragma once
#include <gdiplus.h>
#include "model.hpp"

namespace pd {
using namespace Gdiplus;
using S=std::string;
constexpr unsigned black=0x090a0b,white=0xf5f6f7,muted=0x96979f,mint=0x87efaf,red=0xff6480,panel=0x181a1d;
inline S num(double n,int digits=2){
    char b[64];snprintf(b,sizeof b,"%.*f",digits,n);return b;
}
inline S shortNum(double v){
    if(v>=1e9)return num(v/1e9,1)+"B";
    if(v>=1e6)return num(v/1e6,1)+"M";
    if(v>=1e3)return num(v/1e3,1)+"K";
    return num(v);
}
inline std::wstring wide(const S& s){
    int n=MultiByteToWideChar(CP_UTF8,0,s.data(),int(s.size()),nullptr,0);
    std::wstring out(n,0);MultiByteToWideChar(CP_UTF8,0,s.data(),int(s.size()),out.data(),n);
    return out;
}
struct View{
    Graphics& g;
    static Color color(unsigned rgb){return Color(0xff000000|rgb);}
    void box(float x,float y,float w,float h,float r,unsigned c){
        SolidBrush b(color(c));
        if(!r){g.FillRectangle(&b,x,y,w,h);return;}
        GraphicsPath p;float d=2*r;
        p.AddArc(x,y,d,d,180,90);p.AddArc(x+w-d,y,d,d,270,90);
        p.AddArc(x+w-d,y+h-d,d,d,0,90);p.AddArc(x,y+h-d,d,d,90,90);
        p.CloseFigure();g.FillPath(&b,&p);
    }
    void label(S s,float x,float y,float w,float size,unsigned c=white,bool bold=false,int align=0){
        auto t=wide(s);
        Font font(L"Segoe UI",size,bold?FontStyleBold:FontStyleRegular,UnitPixel);
        SolidBrush b(color(c));StringFormat f;
        f.SetAlignment(StringAlignment(align));f.SetLineAlignment(StringAlignmentCenter);
        f.SetFormatFlags(StringFormatFlagsNoWrap);f.SetTrimming(StringTrimmingEllipsisCharacter);
        g.DrawString(t.data(),int(t.size()),&font,RectF(x,y,w,size*1.65f),&f,&b);
    }
    void ring(float x,float y,float w,float h,float r,unsigned bg=0x101c19,unsigned accent=mint){
        box(x,y,w,h,r,0x243b33);
        box(x+1,y+1,w-2,h-2,r-1,accent);
        box(x+2.6f,y+2.6f,w-5.2f,h-5.2f,r-2.6f,bg);
    }
    void avatar(Feed& f,const Coin& c,int x,int y){
        auto it=f.icons.find(c.mint);
        box(x,y,48,48,13,0x24282c);
        if(it!=f.icons.end()&&it->second.size()==48*48*4){
            Bitmap icon(48,48,48*4,PixelFormat32bppPARGB,it->second.data());
            GraphicsPath clip;
            clip.AddArc(x,y,22,22,180,90);clip.AddArc(x+26,y,22,22,270,90);
            clip.AddArc(x+26,y+26,22,22,0,90);clip.AddArc(x,y+26,22,22,90,90);
            clip.CloseFigure();
            auto state=g.Save();g.SetClip(&clip);
            g.DrawImage(&icon,x,y,48,48);g.Restore(state);
        }else label(c.symbol.substr(0,2),x,y+8,48,18,mint,true,1);
        box(x+33,y+33,19,19,9,black);
        for(int i=0;i<3;i++)box(x+37,y+37+i*4,11,2,1,i==0?mint:i==1?0x52bbf9:0xab81ff);
    }
    void nav(int tab){
        box(21,642,318,64,32,0x303034);
        box(22,643,316,62,31,0x141416);
        for(int i=0;i<3;i++){
            int x=80+i*100;
            bool on=i==tab;
            if(on)box(x-45,647,90,54,27,0x343538);
            unsigned fg=on?white:0xb1b1b8;
            Pen p(color(fg),2.1f);p.SetLineJoin(LineJoinRound);
            if(!i){
                auto s=g.Save();g.TranslateTransform(float(x),664.f);g.RotateTransform(-43.f);
                g.DrawArc(&p,-12,-6,12,12,90.f,180.f);g.DrawArc(&p,0,-6,12,12,-90.f,180.f);
                g.DrawLine(&p,-6,-6,6,-6);g.DrawLine(&p,-6,6,6,6);g.DrawLine(&p,0,-6,0,6);g.Restore(s);
            }else if(i==1){
                g.DrawRectangle(&p,x-10,656,20,16);box(x+2,661,10,7,3,fg);
                box(x+4,663,3,3,1,black);g.DrawLine(&p,x-9,659,x+9,659);
            }else{
                g.DrawEllipse(&p,x-5,653,10,10);
                g.DrawArc(&p,x-10,666,20,12,180.f,180.f);
            }
            label(std::array<S,3>{"Coins","Portfolio","Profile"}[i],x-45,677,90,12,on?mint:fg,true,1);
        }
    }
    void loading(Feed& f){
        if(f.listFailed){
            box(147,243,66,66,33,0x321d26);label("!",147,249,66,31,red,true,1);
            label(f.rateFailed?"Connection unavailable":"Market unavailable",10,323,340,21,white,true,1);
            label("Check your connection or service access.",8,367,344,14,muted,false,1);
            label("Your wallet is saved locally.",8,392,344,14,muted,false,1);
            auto t=now();label("Retry in "+std::to_string(f.retryAt>t?(f.retryAt-t+999)/1000:0)+"s",10,447,340,16,mint,true,1);
            return;
        }
        for(int i=0;i<5;i++){
            int y=146+i*87;
            int shade=31+int(10*std::sin(now()/235.-i*.76));
            unsigned c=0x010101*shade+0x000103;
            box(18,y,54,54,15,c);box(86,y+6,115-i%3*17,16,7,c);
            box(86,y+36,62,11,5,c);box(259,y+7,81,18,8,c);box(282,y+36,58,14,6,c);
        }
    }
    void profile(App& a){
        auto& w=a.wallet;auto& f=a.feed;
        label("Profile",16,65,215,29,white,true);
        label("Local wallet",197,84,144,14,muted,false,2);
        box(15,129,330,116,22,0x10251f);
        label("Cash balance",31,145,151,14,0xa0c9b8);
        label("Solana",181,145,148,14,0xa0c9b8,false,2);
        label("$"+num(w.usd),29,172,153,22,white,true);
        label(num(w.sol,4)+" SOL",179,172,150,20,mint,true,2);
        label(a.fresh()?"1 SOL  =  $"+num(f.rate):f.rateFailed?"SOL/USD offline":"Updating SOL/USD…",31,210,292,13,muted);
        if(a.profileRow==0)ring(13,266,334,55,18,panel);
        for(int i=0;i<2;i++){
            label(i?"Quick orders":"SOL wallet",19+i*162,276,160,17,a.presets==bool(i)?white:muted,true,1);
            if(a.presets==bool(i))box(50+i*162,310,96,3,1,mint);
        }
        for(int i=1;i<=2;i++){
            int y=284+i*63;
            if(a.profileRow==i)ring(15,y,330,56,16);
            else box(15,y,330,56,16,panel);
            label(a.presets?(i==1?"Buy amount":"Sell portion"):(i==1?"Direction":"Use balance"),30,y+14,131,16,white,true);
            S value=a.presets?(i==1?num(a.amount())+" SOL":std::to_string(a.percents[a.ask])+"%"):
                (i==1?(a.deposit?"USD → SOL":"SOL → USD"):num(a.fraction()*100,0)+"%");
            label(value+"  ›",159,y+13,170,17,mint,true,2);
        }
        if(a.presets){
            label("Applied automatically to every coin.",10,494,340,15,muted,false,1);
            label("↑ ↓ on a chart also updates these sizes.",10,520,340,14,muted,false,1);
        }else{
            if(a.profileRow==3)ring(12,502,336,65,21,black);
            box(18,508,324,53,16,a.fresh()?mint:panel);
            S receive=a.fresh()?(a.deposit?num(w.usd*a.fraction()/f.rate,4)+" SOL":"$"+num(w.sol*a.fraction()*f.rate)):"";
            label(a.fresh()?"Get "+receive:"Waiting for rate",18,518,324,19,a.fresh()?black:muted,true,1);
        }
    }
    void draw(App& a){
        auto& f=a.feed;auto& w=a.wallet;
        std::set<S> visible;
        g.SetSmoothingMode(SmoothingModeAntiAlias);g.SetTextRenderingHint(TextRenderingHintAntiAliasGridFit);
        g.Clear(color(black));
        box(18,19,30,30,15,mint);label("P",18,16,30,21,black,true,1);
        label("Pump Dump",55,16,171,20,white,true);
        label("PAPER",246,20,100,14,mint,true,2);
        box(18,60,324,1,0,0x28282c);
        if(!a.detail&&a.tab==2)profile(a);
        else if(!a.detail){
            label(a.tab?"Portfolio":"Coins",16,65,161,28,white,true);
            label(num(w.sol,4)+" SOL",174,76,168,17,mint,true,2);
            auto rows=a.items();
            a.index=std::clamp(a.index,0,std::max(0,int(rows.size())-1));
            label(a.tab?"OPEN POSITIONS":"PUMP.FUN   /   MCAP · 24H",16,113,218,13,muted,true);
            label(a.tab?"VALUE / P&L":f.listFailed?"Offline":f.listAt?num((now()-f.listAt)/1000,0)+"s ago":"Updating",233,112,110,13,muted,true,2);
            if(rows.empty()&&!a.tab)loading(f);
            if(rows.empty()&&a.tab){
                label("No positions yet",20,314,320,20,white,true,1);
                label("Get SOL in Profile, then open Coins",10,353,340,15,muted,false,1);
            }
            int start=std::max(0,a.index-4);
            for(int i=start;i<int(rows.size())&&i<start+5;i++){
                auto& c=rows[i];int y=151+88*(i-start);
                if(a.index==i)ring(9,y,342,80,19);
                else box(18,y+83,324,1,0,0x202023);
                visible.insert(c.mint);avatar(f,c,21,y+15);
                label(c.name,80,y+9,149,17,white,true);
                label(c.symbol,80,y+40,148,14,muted);
                double v=c.cap,pc=c.change;
                if(a.tab){
                    auto& p=w.positions.at(c.mint);v=c.price*p.units;
                    pc=p.costSol*f.rate>0?(v/(p.costSol*f.rate)-1)*100:0;
                }
                bool live=f.stamps[c.mint]&&now()-f.stamps[c.mint]<150000&&!f.listFailed;
                label(v>0?"$"+shortNum(v):"—",227,y+8,108,18,live?white:muted,true,2);
                if(c.price>0&&(!a.tab||a.fresh())&&live){
                    box(248,y+42,87,24,7,pc>=0?0x10361e:0x401820);
                    label((pc>=0?"+":"")+num(pc,1)+"%",248,y+42,87,14,pc>=0?mint:red,true,1);
                }else label("Last known",224,y+41,110,13,muted,false,2);
            }
        }else{
            auto& c=f.latest.at(f.focus);
            visible.insert(c.mint);avatar(f,c,18,80);
            label(c.symbol,76,73,148,19,white,true);
            label(c.mint.substr(0,5)+"…"+c.mint.substr(c.mint.size()>4?c.mint.size()-4:0),76,105,143,14,muted);
            label("$"+shortNum(c.cap),217,78,126,18,white,true,2);
            label("MKT CAP",218,107,125,12,muted,true,2);
            label("$"+num(c.price,c.price<.001?9:6),15,148,244,24,white,true);
            auto& h=f.history[c.mint];
            label(!f.stamps[c.mint]?"Sync":num((now()-f.stamps[c.mint])/1000,0)+"s ago",244,157,98,14,muted,false,2);
            for(int y=210;y<396;y+=19)for(int x=20;x<345;x+=16)box(x,y,2,2,1,0x292b2e);
            if(h.size()>1){
                auto [lo,hi]=std::minmax_element(h.begin(),h.end());
                Pen pen(color(h.back()>=h.front()?mint:red),3);
                auto py=[&](double v){return float(*hi==*lo?301:382-157*(v-*lo)/(*hi-*lo));};
                for(size_t i=1;i<h.size();i++){
                    float dx=312.f/(h.size()-1);
                    g.DrawLine(&pen,20.f+(i-1)*dx,py(h[i-1]),20.f+i*dx,py(h[i]));
                }
                box(327,py(h.back())-5,10,10,5,white);
            }else label("Collecting live prices",18,282,324,16,muted,false,1);
            label("Session   ·   "+std::to_string(h.size())+" quotes",16,399,174,13,muted);
            label("Liq  $"+shortNum(c.liquidity),187,399,155,13,muted,false,2);
            double held=w.positions.count(c.mint)?w.positions.at(c.mint).units:0;
            label(num(w.sol,4)+" SOL",16,433,156,16,white,true);
            label(shortNum(held)+" "+c.symbol,172,433,171,16,white,true,2);
            for(int i=0;i<2;i++){
                int x=13+i*169;
                bool selected=a.buy==!i;
                unsigned accent=i?red:mint;
                if(selected)ring(x,491,165,83,20,black,accent);
                box(x+6,497,153,71,15,selected?accent:panel);
                label(i?"Sell":"Buy",x+6,500,153,21,selected?black:white,true,1);
                label(i?std::to_string(a.percents[a.ask])+"%":num(a.amount())+" SOL",x+6,534,153,16,selected?black:muted,true,1);
            }
        }
        f.requestIcons(std::move(visible));
        bool pending=f.order||f.result;
        S info=a.locked?"Storage locked · settings in RAM":pending?"Order pending…":now()<a.until?a.notice:a.unsaved?"Settings in memory only":
            a.detail&&f.quoteFailed?"Price unavailable · retrying":
            f.rateFailed?"SOL/USD offline · trades paused":
            !a.detail&&a.tab==2?(a.profileRow==0?"Enter  ·  Switch section":a.profileRow==3?"Enter  ·  Exchange":"Enter  ·  Change value"):
            a.detail?"↑ ↓  Size      ← →  Side      Enter  Trade":
            f.listFailed?"Market unavailable · retrying":!f.listAt?"Updating quotes…":a.tab?"Open a position to sell":"";
        label(info,7,599,346,14,(f.rateFailed||f.quoteFailed||a.locked||a.unsaved)?red:muted,true,1);
        nav(a.tab);
    }
};
}
