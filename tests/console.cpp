#include "ledger.hpp"
#include <iostream>
#include <sstream>
int main(){
 pd::Ledger w;std::string line;
 while(std::getline(std::cin,line)){
 std::istringstream in(line);std::string cmd;double f=0,r=0,p=0,l=0;
 in>>cmd>>f>>r>>p>>l;
 bool ok=false;
 if(cmd=="usd"||cmd=="sol")ok=w.exchange(cmd=="sol",f,r);
 if(cmd=="buy"||cmd=="sell")ok=w.trade(cmd=="buy","11111111111111111111111111111111","TEST",f,p,l,r);
 if(cmd=="load")ok=w.restore(line.substr(5));
 std::cout<<(ok?"OK ":"NO ")<<w.serialize()<<"\n";
 }
}
