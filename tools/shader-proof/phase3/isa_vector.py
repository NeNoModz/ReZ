"""Offline LLVM AMDGPU probe for a generic bounded raw-buffer loads.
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
tm=machine(t,triple,b"gfx1101",b"",3,0,0)
assert tm

for name,code in [
("scalar", """
 %a = call i32 @llvm.amdgcn.raw.buffer.load.i32(<4 x i32> %desc, i32 %off, i32 0, i32 0)
 %o1 = add i32 %off, 4
 %b = call i32 @llvm.amdgcn.raw.buffer.load.i32(<4 x i32> %desc, i32 %o1, i32 0, i32 0)
 %o2 = add i32 %off, 8
 %c = call i32 @llvm.amdgcn.raw.buffer.load.i32(<4 x i32> %desc, i32 %o2, i32 0, i32 0)
 %o3 = add i32 %off, 12
 %d = call i32 @llvm.amdgcn.raw.buffer.load.i32(<4 x i32> %desc, i32 %o3, i32 0, i32 0)
 %v0 = insertelement <4 x i32> poison, i32 %a, i32 0
 %v1 = insertelement <4 x i32> %v0, i32 %b, i32 1
 %v2 = insertelement <4 x i32> %v1, i32 %c, i32 2
 %v = insertelement <4 x i32> %v2, i32 %d, i32 3
"""),("wide","""
 %v = call <4 x i32> @llvm.amdgcn.raw.buffer.load.v4i32(<4 x i32> %desc, i32 %off, i32 0, i32 0)
""")]:
 ir=f"""target triple = "amdgcn-amd-amdhsa"
declare i32 @llvm.amdgcn.workitem.id.x()
declare i32 @llvm.amdgcn.raw.buffer.load.i32(<4 x i32>, i32, i32, i32 immarg)
declare <4 x i32> @llvm.amdgcn.raw.buffer.load.v4i32(<4 x i32>, i32, i32, i32 immarg)
define amdgpu_kernel void @probe(<4 x i32> %desc, ptr addrspace(1) %dst) {{
entry:
 %lane = call i32 @llvm.amdgcn.workitem.id.x()
 %off = shl i32 %lane, 4
 %output = getelementptr <4 x i32>, ptr addrspace(1) %dst, i32 %lane
 {code}
 store <4 x i32> %v, ptr addrspace(1) %output, align 4
 ret void
}}
""".encode()
 m=P(); e=S();assert parse(context,mem(ir,len(ir),b"probe"),C.byref(m),C.byref(e))==0,e.value
 assert not run(m,b"default<O3>",tm,opts)
 out=P();assert emit(tm,m,0,C.byref(e),C.byref(out))==0,e.value
 asm=C.string_at(start(out),size(out)).decode()
 Path(__file__).with_name(name+".gfx1101.s").write_text(asm)
 print(name, [l.strip() for l in asm.splitlines() if l.startswith("\t") and not l.strip().startswith(".")][:40])
