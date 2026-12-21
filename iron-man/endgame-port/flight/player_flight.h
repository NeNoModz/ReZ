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
constexpr float maxHeight=100.f, maxRadius=1200.f;
struct Input {
    Vec position{}, origin{};
    float dt{},ground{},rootHeight{},yaw{},forward{},strafe{},vertical{};
    bool groundKnown{}, boost{},land{},focus{},brake{};
};
struct Step { Vec delta{}; float yaw{},pitch{},bank{}; bool touchdown{},valid{},heightLimited{},radiusLimited{}; };
// Normalized radial deadzone preserves direction and the full analog range.
inline Vec stick(float x,float y){
    Vec a{x,y,0};if(!a.finite())return {};
    float n=a.norm();if(n<=.18f)return {};
    return a*(clamp((n-.18f)/.82f,0.f,1.f)/n);
}
inline float dot(Vec a,Vec b){return a.x*b.x+a.y*b.y+a.z*b.z;}
inline Vec tangent(Vec delta,Vec normal){
    if(!delta.finite()||!normal.finite()||normal.norm()<.5f)return {};
    normal=normal*(1/normal.norm());
    // Only remove the into-wall component; never redirect downward/upward or increase travel.
    Vec d=delta-normal*std::min(0.f,dot(delta,normal));
    d.z=clamp(d.z,std::min(0.f,delta.z),std::max(0.f,delta.z));
    if(d.norm()>delta.norm()&&d.norm()>0)d=d*(delta.norm()/d.norm());
    return d;
}
struct PadFrame {
    unsigned buttons{};
    float lx{},ly{},rx{},ry{},lt{},rt{};
};
inline PadFrame gameInputFrame(unsigned bits,const float axes[6]){
    PadFrame p{};
    constexpr unsigned gi[]={1,2,4,8,16,32,64,128,256,512,1024,2048,4096,8192};
    constexpr unsigned xi[]={0x10,0x20,0x1000,0x2000,0x4000,0x8000,1,2,4,8,0x100,0x200,0x40,0x80};
    for(unsigned j=0;j<14;j++)if(bits&gi[j])p.buttons|=xi[j];
    auto axis=[](float v){return std::isfinite(v)?clamp(v,-1,1):0.f;};
    p.lt=clamp(axis(axes[0]),0,1);p.rt=clamp(axis(axes[1]),0,1);
    p.lx=axis(axes[2]);p.ly=axis(axes[3]);p.rx=axis(axes[4]);p.ry=axis(axes[5]);return p;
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
        s.heightLimited=next.z>ceil;
        if(ceil<floor){next.z=i.position.z;velocity.z=0;}
        else {
        next.z=clamp(next.z,std::min(i.position.z,floor),std::max(i.position.z,ceil));
        if(next.z<floor&&next.z<i.position.z)next.z=i.position.z;
        if(next.z>ceil&&next.z>i.position.z)next.z=i.position.z;
        }
        Vec radial=next-i.origin;radial.z=0;
        if(radial.norm()>maxRadius){
            s.radiusLimited=true;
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


