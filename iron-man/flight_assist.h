// Frame-rate-independent vertical stabilization for a velocity-driven flight controller.
#pragma once
#include <algorithm>
#include <cmath>
namespace flight_assist {
struct Lift {
    float remaining=0, hold=0;
    bool holding=false;
    void reset(){remaining=hold=0;holding=false;}
    void start(){remaining=1.5f;holding=false;}
    void tick(float dt,float height){
        if(!std::isfinite(dt)||dt<=0)return;
        remaining=(std::max)(0.f,remaining-(std::min)(dt,.1f));
        if(std::isfinite(height)&&height>=2.5f)remaining=0;
    }
    bool ground(bool airborne,float height,bool flying,bool landing,bool descending) const{
        if(airborne||!std::isfinite(height)||height<0||height>1.12f)return false;
        // During ascent or hover the game may report contact for a few frames.
        return !flying||(remaining<=0&&(landing||descending));
    }
    float vertical(float wanted,float z,float dt,bool landing,bool moving){
        const float gravity=9.81f*std::clamp(dt,0.f,.1f);
        if(landing){holding=false;remaining=0;return wanted;}
        if(remaining>0){holding=false;return 7.f;}
        if(moving||!std::isfinite(z)){holding=false;return wanted+gravity;}
        if(!holding){hold=z;holding=true;}
        return std::clamp((hold-z)*4.f,-5.f,5.f)+gravity;
    }
};
}
