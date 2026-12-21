#include "player_flight.h"
#include <cassert>
#include <iostream>
using namespace rez85::flight;
int main(){
    Motion m;m.start(0);Input i{};i.position={0,0,1.5f};i.origin={0,0,1};i.ground=0;i.rootHeight=1;i.groundKnown=true;i.focus=true;i.dt=1.f/60;i.forward=1;
    float maxStep=0;for(int n=0;n<600;n++){auto s=m.tick(i);assert(s.valid);maxStep=std::max(maxStep,s.delta.norm());i.position=i.position+s.delta;assert(i.position.y<=48.001f);}
    assert(i.position.y>40&&maxStep<=7.f/60+.001f);
    i.forward=0;i.vertical=1;i.boost=true;
    for(int n=0;n<600;n++){auto s=m.tick(i);assert(s.valid);i.position=i.position+s.delta;assert(i.position.z<=13.001f);}
    assert(i.position.z>12);
    i.land=true;bool done=false;for(int n=0;n<1000;n++){auto s=m.tick(i);assert(s.valid&&s.delta.x==0&&s.delta.y==0);i.position=i.position+s.delta;assert(i.position.z>=1.059f);if(s.touchdown){done=true;break;}}
    assert(done);
    i.groundKnown=false;assert(!m.tick(i).valid);
    i.groundKnown=true;i.dt=INFINITY;assert(!m.tick(i).valid);
    m.start(0);i.dt=1;i.land=false;i.vertical=1;i.position={0,0,1.5f};
    assert(m.tick(i).delta.norm()<=.65f);
    std::cout<<"player carrier motion: bounds, acceleration, landing and invalid ground passed\n";
}
