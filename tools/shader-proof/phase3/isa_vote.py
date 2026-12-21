"""Offline LLVM AMDGPU probe for a generic logical Wave64 vote exchange.
Not the Windows D3D12 driver. No game data used.
"""
import ctypes as C
from pathlib import Path
L=C.CDLL("libLLVM-19.so")
P=C.c_void_p; I=C.c_int; S=C.c_char_p
def bind(n,r,*a):
 f=getattr(L,n);f.restype=r;f.argtypes=a;return f
for suffix in ["TargetInfo","Target","TargetMC","AsmPrinter"]:
 bind("LLVMInitializeAMDGPU"+suffix,None)()
context=bind("LLVMContextCreate",P)()
mem=bind("LLVMCreateMemoryBufferWithMemoryRangeCopy",P,S,C.c_size_t,S)
parse=bind("LLVMParseIRInContext",I,P,P,C.POINTER(P),C.POINTER(S))
targetfn=bind("LLVMGetTargetFromTriple",I,S,C.POINTER(P),C.POINTER(S))
machine=bind("LLVMCreateTargetMachine",P,P,S,S,S,I,I,I)
emit=bind("LLVMTargetMachineEmitToMemoryBuffer",I,P,P,I,C.POINTER(S),C.POINTER(P))
start=bind("LLVMGetBufferStart",P,P)
size=bind("LLVMGetBufferSize",C.c_size_t,P)
opts=bind("LLVMCreatePassBuilderOptions",P)()
run=bind("LLVMRunPasses",P,P,S,P,P)
t=P(); err=S(); triple=b"amdgcn-amd-amdhsa"
assert targetfn(triple,C.byref(t),C.byref(err))==0
tm=machine(t,triple,b"gfx1101",b"+wavefrontsize64,-wavefrontsize32",3,0,0)
assert tm

for name,code in [
("lds", """
 %g = lshr i32 %lane, 6
 %p = getelementptr [4 x i32], ptr addrspace(3) @flags, i32 0, i32 %g
 %low = and i32 %lane, 63
 %rep = icmp eq i32 %low, 0
 br i1 %rep,label %init,label %sync1
init:
 store volatile i32 0,ptr addrspace(3) %p
 br label %sync1
sync1:
 call void @llvm.amdgcn.s.barrier()
 br i1 %pred,label %yes,label %sync2
yes:
 store volatile i32 1,ptr addrspace(3) %p
 br label %sync2
sync2:
 call void @llvm.amdgcn.s.barrier()
 %r = load volatile i32,ptr addrspace(3) %p
"""),("wave","""
 %mask = call i64 @llvm.amdgcn.ballot.i64(i1 %pred)
 %any = icmp ne i64 %mask, 0
 %r = zext i1 %any to i32
""")]:
 ir=f"""target triple = "amdgcn-amd-amdhsa"
@flags = internal addrspace(3) global [4 x i32] undef
declare i32 @llvm.amdgcn.workitem.id.x()
declare void @llvm.amdgcn.s.barrier()
declare i64 @llvm.amdgcn.ballot.i64(i1)
define amdgpu_kernel void @probe(ptr addrspace(1) %src,ptr addrspace(1) %dst) #0 {{
entry:
 %lane = call i32 @llvm.amdgcn.workitem.id.x()
 %in = getelementptr i32,ptr addrspace(1) %src,i32 %lane
 %v = load i32,ptr addrspace(1) %in
 %pred = icmp ne i32 %v,0
 %out = getelementptr i32,ptr addrspace(1) %dst,i32 %lane
 {code}
 store i32 %r,ptr addrspace(1) %out
 ret void
}}
attributes #0 = {{ "amdgpu-flat-work-group-size"="256,256" "target-features"="+wavefrontsize64,-wavefrontsize32" }}
""".encode()
 m=P(); e=S();assert parse(context,mem(ir,len(ir),b"probe"),C.byref(m),C.byref(e))==0,e.value
 assert not run(m,b"default<O3>",tm,opts)
 out=P();assert emit(tm,m,0,C.byref(e),C.byref(out))==0,e.value
 asm=C.string_at(start(out),size(out)).decode()
 Path(__file__).with_name(name+".gfx1101.s").write_text(asm)
 ins=[l.strip() for l in asm.splitlines() if l.startswith("\t") and not l.strip().startswith(".")]
 print(name,len(ins),ins[:50])
