#pragma once
#include <algorithm>
#include <cmath>

// REZ85: original bounded carrier motion, independent of the native ABI.
namespace rez85::flight {
struct Vec {
    float x{},y{},z{};
    Vec operator+(Vec b) const{return {x+b.x,y+b.y,z+b.z};}
    Vec operator-(Vec b) const{return {x-b.x,y-b.y,z-b.z};}
    Vec operator*(float k) const{return {x*k,y*k,z*k};}
    float norm() const{return std::sqrt(x*x+y*y+z*z);}
    bool finite()const{return std::isfinite(x)&&std::isfinite(y)&&std::isfinite(z);}
};
inline float clamp(float v,float lo,float hi){return std::clamp(v,lo,hi);}
constexpr float maxHeight=12.f, maxRadius=48.f;
struct Input {
    Vec position{}, origin{};
    float dt{},ground{},rootHeight{},yaw{},forward{},strafe{},vertical{};
    bool groundKnown{}, boost{},land{},focus{};
};
struct Step { Vec delta{}; float yaw{},pitch{},bank{}; bool touchdown{},valid{}; };
class Motion {
    Vec velocity{};
    float heading{},pitch{},bank{};
public:
    void start(float yaw){velocity={};heading=yaw;pitch=bank=0;}
    void brake(){velocity={};}
    Step tick(const Input& i){
        Step s{};
        if(!i.position.finite()||!i.origin.finite()||!std::isfinite(i.dt)||i.dt<=0||
           !std::isfinite(i.yaw)||!std::isfinite(i.forward)||!std::isfinite(i.strafe)||
           !std::isfinite(i.vertical)||!std::isfinite(i.rootHeight)||
           !i.groundKnown||!std::isfinite(i.ground)){brake();return s;}
        float dt=std::min(i.dt,.05f), clear=i.position.z-i.ground-i.rootHeight;
        Vec goal{};
        const float speed=i.boost?12.f:7.f;
        if(i.land){
            goal.z=-clamp(clear*1.6f,0.f,2.5f);
        }else if(i.focus){
            float f=clamp(i.forward,-1,1),r=clamp(i.strafe,-1,1);
            Vec d{-std::sin(i.yaw)*f+std::cos(i.yaw)*r,std::cos(i.yaw)*f+std::sin(i.yaw)*r,0};
            if(d.norm()>1)d=d*(1/d.norm());
            goal=d*speed;goal.z=clamp(i.vertical,-1,1)*3.f;
        }
        Vec dv=goal-velocity;
        float limit=(goal.norm()<velocity.norm()?18.f:10.f)*dt;
        if(dv.norm()>limit)dv=dv*(limit/dv.norm());
        velocity=velocity+dv;
        // Landing is vertical, never continue the previous cruise during descent.
        if(i.land){velocity.x=velocity.y=0;velocity.z=std::min(0.f,velocity.z);}
        const float floor=i.ground+i.rootHeight+(i.land?.06f:.45f);
        const float ceil=std::min(i.origin.z+maxHeight,i.ground+i.rootHeight+maxHeight);
        Vec next=i.position+velocity*dt;
        if(ceil<floor){brake();return s;}
        next.z=clamp(next.z,std::min(i.position.z,floor),std::max(i.position.z,ceil));
        if(next.z<floor&&next.z<i.position.z)next.z=i.position.z;
        if(next.z>ceil&&next.z>i.position.z)next.z=i.position.z;
        Vec radial=next-i.origin;radial.z=0;
        if(radial.norm()>maxRadius){
            // If the surface/host displaced us beyond the radius, stop outbound motion;
            // never snap back by a long step.
            const float old=std::hypot(i.position.x-i.origin.x,i.position.y-i.origin.y);
            if(radial.norm()>old){next.x=i.position.x;next.y=i.position.y;velocity.x=velocity.y=0;}
        }
        float horizontal=std::hypot(velocity.x,velocity.y);
        float desired=horizontal>.5f?std::atan2(-velocity.x,velocity.y):heading;
        float turn=std::remainder(desired-heading,6.28318530718f);
        heading=std::remainder(heading+clamp(turn,-2.3f*dt,2.3f*dt),6.28318530718f);
        float blend=1-std::exp(-5.f*dt);
        float lean=i.land?0.f:-clamp(horizontal/12.f,0,1)*.60f;
        pitch+=(lean-pitch)*blend;
        float roll=i.land?0.f:clamp(-turn*.3f,-.20f,.20f);
        bank+=(roll-bank)*blend;
        s.delta=next-i.position;s.yaw=heading;s.pitch=pitch;s.bank=bank;
        s.touchdown=i.land&&clear<=.15f&&std::abs(pitch)<.06f&&std::abs(bank)<.06f;
        s.valid=s.delta.finite()&&s.delta.norm()<=.65f;
        if(!s.valid)brake();
        return s;
    }
};
} // namespace rez85::flight
