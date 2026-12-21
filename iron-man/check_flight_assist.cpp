#include "flight_assist.h"
#include <cassert>
#include <cstdio>
int main(){
    for(float dt:{1.f/30,1.f/60,1.f/144}){
        flight_assist::Lift lift;
        assert(lift.ground(false,.1f,false,false,false));
        lift.start();
        for(int i=0;i<int(.7f/dt);++i){
            lift.tick(dt,.1f);
            assert(!lift.ground(false,.1f,true,false,false));
            assert(lift.vertical(0,0,dt,false,false)==7.f);
        }
        lift.tick(dt,3.f);
        assert(lift.remaining==0);
        // Simulate gravity in a discrete velocity-based integrator.
        float z=3.f;
        for(int i=0;i<int(10.f/dt);++i) {
            float vz=lift.vertical(0,z,dt,false,false);
            z+=(vz-9.81f*dt)*dt;
        }
        assert(std::fabs(z-3.f)<.001f);
        assert(!lift.ground(false,.1f,true,false,false));
        assert(lift.ground(false,.1f,true,true,false));
        assert(!lift.ground(true,.1f,true,true,false));
        assert(lift.vertical(-1.5f,0,dt,true,false)==-1.5f);
    }
    std::puts("FLIGHT_ASSIST_OK");
}
