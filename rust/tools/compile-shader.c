// A minimal replacement for fxc.exe that calls the d3dcompiler_47.dll of Windows.
// Usage: compile-shader.exe <input.hlsl> <entry> <profile> <output.cso>
// Same as: fxc /nologo /T <profile> /E <entry> /O3 /Fo <output.cso> <input.hlsl>
#include <windows.h>
#include <d3dcompiler.h>
#include <stdio.h>

int wmain(int argc, wchar_t **argv) {
    if (argc != 5) {
        fprintf(stderr, "usage: compile-shader <input> <entry> <profile> <output>\n");
        return 2;
    }
    char entry[128], profile[32];
    if (!WideCharToMultiByte(CP_UTF8, 0, argv[2], -1, entry, sizeof entry, NULL, NULL) ||
        !WideCharToMultiByte(CP_UTF8, 0, argv[3], -1, profile, sizeof profile, NULL, NULL)) {
        fprintf(stderr, "bad arguments\n");
        return 2;
    }
    ID3DBlob *code = NULL, *errors = NULL;
    HRESULT hr = D3DCompileFromFile(argv[1], NULL, D3D_COMPILE_STANDARD_FILE_INCLUDE, entry,
                                    profile, D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &code, &errors);
    if (errors)
        fprintf(stderr, "%s", (const char *)errors->lpVtbl->GetBufferPointer(errors));
    if (FAILED(hr)) {
        fprintf(stderr, "%s: compile failed, hr=0x%08lx\n", entry, (unsigned long)hr);
        return 1;
    }
    hr = D3DWriteBlobToFile(code, argv[4], TRUE);
    if (FAILED(hr)) {
        fprintf(stderr, "%s: write failed, hr=0x%08lx\n", entry, (unsigned long)hr);
        return 1;
    }
    return 0;
}
