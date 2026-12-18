#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <cassert>
#include <cstdio>
#include <string>
#include "rez_typography.h"
static int textures = 0, images = 0;
static float lastW = 0.f, lastH = 0.f;
int createTexture(const char* path) {
    assert(path && GetFileAttributesA(path) != INVALID_FILE_ATTRIBUTES);
    return textures++;
}
void drawImage(int id, float x, float y, float w, float h, float alpha) {
    assert(id >= 0 && x >= 0.f && y >= 0.f && w > 0.f && h > 0.f && alpha >= 0.f && alpha <= 1.f);
    ++images; lastW = w; lastH = h;
}
int main() {
    const std::string title = "Car & Vehicle Spawner";
    float width = 0.f;
    assert(rezstyle::heading(title, 0.05f, 0.2f, 0.03f, 0.25f, 1.f, 2560.f, 1440.f, &width));
    assert(width <= 0.25f && lastW == width && lastH <= 0.03f && textures == 1);
    assert(rezstyle::heading(title, 0.05f, 0.2f, 0.03f, 0.1f, 0.5f, 1920.f, 1080.f));
    assert(textures == 1 && images == 2 && lastW <= 0.1f);
    assert(!rezstyle::heading("", 0.05f, 0.2f, 0.03f, 0.25f, 1.f, 2560.f, 1440.f));
    std::puts("REZ_TYPOGRAPHY_OK: script phrases render, fit their region, reuse cached textures and preserve empty-text fallback");
}
