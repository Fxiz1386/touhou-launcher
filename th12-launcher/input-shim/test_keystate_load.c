/*
 * Prueba de carga del plugin touhou_keystate.dll bajo Wine. Se compila como
 * game.exe y se ejecuta en una carpeta con data.cga (como TH17.5): carga el
 * plugin igual que THCrap, llama a thcrap_plugin_init y comprueba que la
 * entrada GetAsyncKeyState de este ejecutable apunta al plugin y que
 * GetProcAddress entrega las versiones traducidas (ruta del juego real).
 */
#include <windows.h>
#include <stdio.h>

typedef int (__cdecl *PFN_init)(void);

static BOOL inside_module(HMODULE mod, void *addr)
{
    MEMORY_BASIC_INFORMATION mbi;
    if (VirtualQuery(addr, &mbi, sizeof(mbi)) == 0) {
        return FALSE;
    }
    return (HMODULE)mbi.AllocationBase == mod;
}

int main(void)
{
    /* Referencia directa: obliga a importar GetAsyncKeyState desde user32. */
    SHORT (WINAPI *volatile before)(int) = GetAsyncKeyState;
    HMODULE plugin = LoadLibraryA("touhou_keystate.dll");
    PFN_init init;
    int rc;

    if (plugin == NULL) {
        printf("FAIL: no se pudo cargar touhou_keystate.dll\n");
        return 1;
    }
    init = (PFN_init)(void *)GetProcAddress(plugin, "thcrap_plugin_init");
    if (init == NULL) {
        printf("FAIL: sin thcrap_plugin_init\n");
        return 1;
    }
    rc = init();
    printf("thcrap_plugin_init=%d\n", rc);
    if (rc != 0) {
        printf("FAIL: el plugin no se activo en game.exe\n");
        return 1;
    }
    (void)before;
    if (!inside_module(plugin, (void *)GetAsyncKeyState)) {
        printf("FAIL: GetAsyncKeyState no apunta al plugin\n");
        return 1;
    }
    /* Como el juego real (mapeado desde data.cga): resolver por GetProcAddress. */
    {
        FARPROC dynamic = GetProcAddress(GetModuleHandleA("user32.dll"), "GetAsyncKeyState");
        FARPROC board = GetProcAddress(GetModuleHandleA("user32.dll"), "GetKeyboardState");
        FARPROC other = GetProcAddress(GetModuleHandleA("user32.dll"), "GetCursorPos");
        if (!inside_module(plugin, (void *)dynamic) || !inside_module(plugin, (void *)board)) {
            printf("FAIL: GetProcAddress no entrega las funciones traducidas\n");
            return 1;
        }
        if (inside_module(plugin, (void *)other)) {
            printf("FAIL: GetProcAddress intercepta funciones ajenas\n");
            return 1;
        }
        printf("GetProcAddress entrega GetAsyncKeyState/GetKeyboardState traducidos\n");
    }
    /* La llamada atraviesa el hook sin fallar. */
    printf("GetAsyncKeyState(VK_UP)=0x%04x\n", (unsigned short)GetAsyncKeyState(VK_UP));
    printf("OK\n");
    return 0;
}
