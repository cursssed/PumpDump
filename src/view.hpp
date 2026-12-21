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
    void avatar(const Coin& c,int x,int y){
        unsigned palette[]={0x403576,0x114a3d,0x79394c,0x245282,0x734820,0x445125};
        size_t hash=std::hash<S>{}(c.mint);
        box(x,y,48,48,13,palette[hash%6]);
        for(int i=0;i<5;i++)for(int j=0;j<3;j++)if((hash>>(j+3*i))&1){
            for(int col:{j,4-j})box(x+7+col*7,y+7+i*7,6,6,1,0xeaffeb);
        }
        box(x+33,y+33,19,19,9,black);
        for(int i=0;i<3;i++)box(x+37,y+37+i*4,11,2,1,i==0?mint:i==1?0x52bbf9:0xab81ff);
    }
    void draw(App& a){
        auto& f=a.feed;auto& w=a.wallet;
        g.SetSmoothingMode(SmoothingModeAntiAlias);g.SetTextRenderingHint(TextRenderingHintAntiAliasGridFit);
        g.Clear(color(black));
        box(18,19,30,30,15,mint);label("P",18,16,30,21,black,true,1);
        label("Pump Dump",55,16,171,20,white,true);
        label("PAPER",246,20,100,14,mint,true,2);
        box(18,60,324,1,0,0x28282c);
        if(!a.detail){
            label("$"+shortNum(w.usd),16,69,175,29,white,true);
            label(num(w.sol,4)+" SOL",182,78,162,17,mint,true,2);
            const char* tabs[]={"Coins","Portfolio","Swap"};
            for(int i=0;i<3;i++){
                label(tabs[i],17+i*110,128,105,18,i==a.tab?white:muted,true,1);
                if(i==a.tab)box(31+i*110,164,77,3,1,white);
            }
            if(a.tab!=2){
                auto rows=a.items();
                a.index=std::clamp(a.index,0,std::max(0,int(rows.size())-1));
                label(a.tab?"OPEN POSITIONS":"PUMP.FUN   /   MCAP · 24H",16,181,218,13,muted,true);
                label(a.tab?"VALUE / P&L":f.listAt?num((now()-f.listAt)/1000,0)+"s ago":"SYNC",233,180,110,13,muted,true,2);
                if(rows.empty()){
                    label(a.tab?"No positions yet":f.busy?"Loading coins...":"Feed unavailable",20,329,320,20,white,true,1);
                    label(a.tab?"Swap USD for SOL, then open Coins":"Retrying automatically",18,372,324,15,muted,false,1);
                }
                int start=std::max(0,a.index-4);
                for(int i=start;i<int(rows.size())&&i<start+5;i++){
                    auto& c=rows[i];int y=215+78*(i-start);
                    if(a.index==i){box(10,y,340,73,15,0x1b2421);box(10,y+17,3,39,1,mint);}
                    avatar(c,19,y+12);
                    label(c.name,76,y+8,157,17,white,true);
                    label(c.symbol,76,y+37,149,14,muted);
                    double v=c.cap,pc=c.change;
                    if(a.tab){
                        auto& p=w.positions.at(c.mint);v=c.price*p.units;
                        pc=p.costSol*f.rate>0?(v/(p.costSol*f.rate)-1)*100:0;
                    }
                    label(a.tab&&now()-f.stamps[c.mint]>=150000?"Refresh":v>0?"$"+shortNum(v):"—",230,y+7,107,17,white,true,2);
                    if(c.price>0&&(!a.tab||a.fresh())&&now()-f.stamps[c.mint]<150000){
                        box(248,y+39,87,24,7,pc>=0?0x10361e:0x401820);
                        label((pc>=0?"+":"")+num(pc,1)+"%",248,y+39,87,14,pc>=0?mint:red,true,1);
                    }
                }
            }else{
                label("SOL / USD",18,186,180,21,white,true);
                label(a.fresh()?"$"+num(f.rate):"Offline",186,186,155,21,a.fresh()?mint:red,true,2);
                for(int i=0;i<8;i++){
                    int y=239+i*43;
                    bool select=(a.buy?0:4)+a.size==i;
                    if(select)box(15,y,330,40,11,mint);
                    label(i<4?"USD   →   SOL":"SOL   →   USD",26,y+6,186,16,select?black:white,true);
                    label(S(std::array<const char*,4>{"10","25","50","100"}[i%4])+"%",219,y+6,111,16,select?black:muted,true,2);
                }
                if(a.fresh())label("Receive  "+(a.buy?num(w.usd*a.fraction()/f.rate,5)+" SOL":"$"+num(w.sol*a.fraction()*f.rate)),15,590,330,17,mint,true,1);
            }
        }else{
            auto& c=f.latest.at(f.focus);
            avatar(c,18,80);
            label(c.symbol,76,73,148,19,white,true);
            label(c.mint.substr(0,5)+"…"+c.mint.substr(c.mint.size()>4?c.mint.size()-4:0),76,105,143,14,muted);
            label("$"+shortNum(c.cap),217,78,126,18,white,true,2);
            label("MKT CAP",218,107,125,12,muted,true,2);
            label("$"+num(c.price,c.price<.001?9:6),15,148,244,24,white,true);
            auto& h=f.history[c.mint];
            label(h.empty()?"Sync":num((now()-f.stamps[c.mint])/1000,0)+"s ago",244,157,98,14,muted,false,2);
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
                box(17+i*166,476,160,40,14,a.buy==!i?white:panel);
                label(i?"Sell":"Buy",17+i*166,481,160,17,a.buy==!i?black:muted,true,1);
            }
            bool available=c.liquidity>0&&!h.empty()&&now()-f.stamps[c.mint]<=20000;
            label(available?"Market order   ·   delayed execution":"Waiting for price and liquidity",15,530,330,15,available?muted:red,false,1);
            box(17,570,326,52,16,a.buy?mint:red);
            label(S(a.buy?"Buy with ":"Sell ")+num(a.fraction()*100,0)+(a.buy?"% of SOL":"% of position"),17,579,326,19,black,true,1);
        }
        bool pending=f.order||f.result;
        S info=a.locked?"Save unreadable - locked":pending?"Order pending...":now()<a.until?a.notice:!a.fresh()?"SOL/USD unavailable":a.detail?"Price can move before fill":"SOL  $"+num(f.rate);
        label(info,10,633,340,15,a.locked?red:mint,true,1);
        box(12,674,336,36,18,panel);
        label(a.detail?"← → Side    ↑ ↓ Size    Enter    Back":"← → Tabs    ↑ ↓ Select    Enter    F7",12,680,336,14,white,true,1);
    }
};
}
