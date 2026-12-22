#include "flight_v2.h"
#include <cassert>
#include <cstdio>
using namespace rezflight;
static Output simulate(float dt){
    Controller c; Input i; i.dt=dt;i.groundKnown=true;c.start({},0,0);
    Output o; for(float t=0;t<3;t+=dt){i.altitude=i.position.z;o=c.tick(i);i.position=i.position+o.velocity*dt;}
    assert(i.position.z>3.5f);assert(o.phase==Phase::Hover);
    i.forward=1;for(float t=0;t<3;t+=dt){i.altitude=i.position.z;o=c.tick(i);i.position=i.position+o.velocity*dt;}
    assert(o.phase==Phase::Cruise&&o.velocity.y>23&&o.pitch<-.9f);
    i.forward=0;for(float t=0;t<2;t+=dt){i.altitude=i.position.z;o=c.tick(i);i.position=i.position+o.velocity*dt;}
    assert(o.velocity.len()<.01f&&std::abs(o.pitch)<.02f);
    i.land=true;for(float t=0;t<10;t+=dt){i.altitude=i.position.z;i.grounded=i.altitude<=.25f;o=c.tick(i);i.position=i.position+o.velocity*dt;if(o.phase==Phase::Finished)break;}
    assert(o.phase==Phase::Finished&&i.position.z>=0);
    return o;
}
int main(){
    for(float dt:{1.f/30,1.f/60,1.f/120})simulate(dt);
    Controller c;c.start({},0,0);Input i;i.dt=.016f;i.groundKnown=true;Output o;
    for(int k=0;k<400;++k)o=c.tick(i);
    assert(o.phase==Phase::Failed&&o.velocity.len()==0);
    c.start({},0,0);i.groundKnown=false;i.land=true;
    for(int k=0;k<100;++k){o=c.tick(i);assert(o.velocity.z>=0);}
    std::puts("Flight v2: liftoff, cruise, braking, landing, blocked lift and unknown ground passed");
}
