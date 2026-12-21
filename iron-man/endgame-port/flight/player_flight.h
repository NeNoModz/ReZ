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
constexpr float maxHeight=80.f, maxRadius=250.f;
struct Input {
    Vec position{}, origin{};
    float dt{},ground{},rootHeight{},yaw{},forward{},strafe{},vertical{};
    bool groundKnown{}, boost{},land{},focus{},brake{};
};
struct Step { Vec delta{}; float yaw{},pitch{},bank{}; bool touchdown{},valid{}; };
// Normalized radial deadzone preserves direction and the full analog range.
inline Vec stick(float x,float y){
    Vec a{x,y,0};if(!a.finite())return {};
    float n=a.norm();if(n<=.18f)return {};
    return a*(clamp((n-.18f)/.82f,0.f,1.f)/n);
}
class HoldChord{
    double since=-1;bool fired=false;
public:
    bool tick(bool down,bool enabled,double now){
        if(!down){since=-1;fired=false;return false;}
        if(!enabled||!std::isfinite(now)){since=-1;fired=true;return false;}
        if(fired)return false;
        if(since<0||now<since)since=now;
        if(now-since<.25)return false;
        fired=true;return true;
    }
};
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
           (i.groundKnown&&!std::isfinite(i.ground))||(i.land&&!i.groundKnown)){brake();return s;}
        float dt=std::min(i.dt,.05f), clear=i.groundKnown?i.position.z-i.ground-i.rootHeight:100.f;
        Vec goal{};
        const float speed=i.boost?30.f:16.f;
        if(i.land){
            goal.z=-clamp(clear*1.6f,0.f,4.f);
        }else if(i.focus&&!i.brake){
            float f=clamp(i.forward,-1,1),r=clamp(i.strafe,-1,1);
            Vec d{-std::sin(i.yaw)*f+std::cos(i.yaw)*r,std::cos(i.yaw)*f+std::sin(i.yaw)*r,0};
            if(d.norm()>1)d=d*(1/d.norm());
            goal=d*speed;goal.z=clamp(i.vertical,-1,1)*6.f;
        }
        if(i.brake&&!i.land)velocity={};
        Vec dv=goal-velocity;
        float limit=(goal.norm()<velocity.norm()?26.f:16.f)*dt;
        if(dv.norm()>limit)dv=dv*(limit/dv.norm());
        velocity=velocity+dv;
        // Landing is vertical, never continue the previous cruise during descent.
        if(i.land){velocity.x=velocity.y=0;velocity.z=std::min(0.f,velocity.z);}
        if(!i.groundKnown)velocity.z=std::max(0.f,velocity.z);
        const float floor=i.groundKnown?i.ground+i.rootHeight+(i.land?.06f:.45f):i.position.z;
        const float ceil=i.origin.z+maxHeight;
        Vec delta=velocity*dt;
        if(delta.norm()>1.25f)delta=delta*(1.25f/delta.norm());
        Vec next=i.position+delta;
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
        float lean=i.land?0.f:-clamp(horizontal/16.f,0,1)*1.16f*clamp((clear-.5f)/1.5f,0,1);
        pitch+=(lean-pitch)*blend;
        float roll=i.land?0.f:clamp(-turn*.35f,-.32f,.32f)*clamp((clear-.5f)/1.5f,0,1);
        bank+=(roll-bank)*blend;
        s.delta=next-i.position;s.yaw=heading;s.pitch=pitch;s.bank=bank;
        s.touchdown=i.land&&clear<=.15f&&std::abs(pitch)<.06f&&std::abs(bank)<.06f;
        s.valid=s.delta.finite()&&s.delta.norm()<=1.251f;
        if(!s.valid)brake();
        return s;
    }
};
} // namespace rez85::flight

