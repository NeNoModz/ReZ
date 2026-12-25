.intel_syntax noprefix
.text
# Windows x64: rcx is the reading, rdx is the output; see StubData in pads.cpp.
    push rsi
    push rbx
    sub rsp, 0x28
    mov rsi, rdx
    movabs r10, 0
    call [r10]
    mov ebx, eax
    test bl, bl
    je done
    test rsi, rsi
    je done
    movabs r10, 0
    call [r10+0x10]
    movabs r10, 0
    cmp rax, [r10+8]
    jae inject
    mov r11d, [r10+0x18]
    and [rsi], r11d
inject:
    cmp rax, [r10+0x20]
    jae camera_left
    movss xmm0, [rsi+4]
    maxss xmm0, [r10+0x28]
    movss [rsi+4], xmm0
    movss xmm0, [rsi+8]
    maxss xmm0, [r10+0x2c]
    movss [rsi+8], xmm0
camera_left:
    xor r11d, r11d
    cmp rax, [r10+0x30]
    jae flight_left
    mov [rsi+4], r11
    jmp clear_left
flight_left:
    cmp rax, [r10+0x40]
    jae camera_right
clear_left:
    mov [rsi+0x0c], r11
camera_right:
    cmp rax, [r10+0x38]
    jae done
    mov [rsi+0x14], r11
done:
    mov eax, ebx
    add rsp, 0x28
    pop rbx
    pop rsi
    ret
