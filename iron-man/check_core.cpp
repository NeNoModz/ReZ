#include "mk46_core.h"
#include <cassert>
#include <cstdio>
#include <limits>
using namespace mk46;
Input valid(float dt=1.f/60) { Input in; in.dt=dt; in.assetReady=in.rigReady=true; return in; }
void arm(Controller& c, Input& in) {
    in.suitUp=true; c.tick(in); in.suitUp=false;
    for(int k=0;k<400;++k)c.tick(in);
    assert(c.tick(in).mode==Mode::Grounded);
}
int main() {
    Controller c;
    auto in=valid();in.suitUp=true;in.assetReady=false;
    assert(c.tick(in).mode==Mode::Off);
    in.assetReady=true;in.rigReady=false;assert(c.tick(in).mode==Mode::Off);
    in=valid();arm(c,in);
    in.takeoff=true;assert(c.tick(in).applyFlight);in.takeoff=false;in.grounded=false;
    in.move={1,1,1};in.boost=true;
    for(int k=0;k<100;++k){auto o=c.tick(in);assert(o.velocity.finite()&&o.velocity.length()<=90.01f);}
    in.move={std::numeric_limits<float>::quiet_NaN(),0,0};assert(c.tick(in).velocity.finite());
    in.move={};in.boost=false;
    for(int k=0;k<180;++k)c.tick(in);
    assert(c.tick(in).velocity.length()<0.01f);
    in.suitDown=true;assert(c.tick(in).mode==Mode::Landing);in.suitDown=false;
    in.grounded=true;auto landed=c.tick(in);assert(landed.mode==Mode::Off&&landed.restoreFlight);
    arm(c,in);in.faceplate=true;c.tick(in);in.faceplate=false;
    for(int k=0;k<60;++k) c.tick(in);
    assert(c.tick(in).faceplate==1);
    in.repulsor=true;assert(c.tick(in).handPulse);assert(!c.tick(in).handPulse);in.repulsor=false;
    in.unibeam=true;int beams=0;
    for(int k=0;k<80;++k)beams+=c.tick(in).chestPulse;
    assert(beams==1);in.unibeam=false;
    in.paused=true;in.repulsor=true;assert(!c.tick(in).handPulse);
    in.paused=false;in.dt=std::numeric_limits<float>::infinity();assert(!c.tick(in).handPulse);
    in=valid();in.alive=false;assert(c.tick(in).mode==Mode::Off);
    // Exponential flight convergence at 30 and 144 Hz for the same elapsed time.
    auto fly=[](int fps){Controller x;auto q=valid(1.f/fps);arm(x,q);q.takeoff=true;x.tick(q);q.takeoff=false;q.grounded=false;q.move={0,1,0};for(int k=0;k<fps*2;++k)x.tick(q);return x.tick(q).velocity.y;};
    assert(std::fabs(fly(30)-fly(144))<0.05f);
    Controller hot;in=valid();arm(hot,in);in.takeoff=true;hot.tick(in);in.takeoff=false;in.grounded=false;in.move={0,1,0};in.boost=true;
    Output out;for(int k=0;k<1600;++k)out=hot.tick(in);
    assert(out.mode==Mode::Landing&&out.applyFlight&&out.velocity.finite());
    in.rigReady=false;assert(hot.tick(in).restoreFlight);
    std::puts("MK46_CORE_OK: asset gates, suit deployment, velocity limits, finite inputs, hover, safe disarm, faceplate, weapon cooldown/charge, pause, death, frame rates, thermal landing");
}
