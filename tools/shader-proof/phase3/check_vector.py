"""Check bounded scalar/vector addresses and per-component OOB semantics."""
import random
rand=random.Random(0x564543)
MAX_BYTE=2147483584
def u32(x):return x&0xffffffff
def load(buf,off):return buf[off//4] if off%4==0 and off//4<len(buf) else 0
def check(base,n,buf):
    assert 2<=n<=16 and base<=MAX_BYTE//4
    old=[load(buf,u32((base+k)<<2)) for k in range(n)]
    new=[]
    for start in range(0,n,4):
        address=u32((base+start)<<2)
        for k in range(min(4,n-start)):
            assert address+4*k==u32((base+start+k)<<2)
            new.append(load(buf,address+4*k))
    assert old==new
n=0
for length in range(65):
    buf=[rand.getrandbits(32) for _ in range(length)]
    for base in range(65):
        for count in (2,3,4,8,16):
            check(base,count,buf);n+=1
for _ in range(100000):
    e=rand.getrandbits(32);off=rand.getrandbits(32)
    # Both bounded address functions clamp the computed sum before dword use.
    base=min(u32(e+off),MAX_BYTE)//4
    check(base,rand.choice((2,3,4,8,16)),[]);n+=1
print(n,"bounded and partial-OOB vector-address cases passed")
