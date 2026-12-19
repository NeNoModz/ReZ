#include <cstdint>
extern "C" __declspec(dllexport) std::uint32_t vicerpf_stream_files(void* out,std::uint32_t max) {
    return !out&&!max?2u:0u;
}
