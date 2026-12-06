/*
 * Plugin de THCrap (32 bits) que da WASD/JKL a TH17.5.
 *
 * TH17.5 lee el teclado con GetAsyncKeyState y guarda sus teclas como VK en
 * system.dat (flechas + Z/X/C de fabrica). No usa DirectInput para el
 * teclado, asi que el proxy dinput8 no le sirve. THCrap carga este DLL desde
 * thcrap/bin y llama a thcrap_plugin_init antes de que arranque el juego.
 *
 * game.exe es solo un cargador: el juego real viene cifrado en data.cga y se
 * mapea a mano, resolviendo sus importaciones con GetProcAddress (QA
 * 2026-12-06: enganchar solo la IAT de game.exe no bastaba). Por eso se
 * engancha GetProcAddress en la IAT de game.exe y, cuando se pide
 * GetAsyncKeyState, GetKeyState o GetKeyboardState, se entrega la version
 * traducida: la tecla asignada OR su tecla moderna (keystate_map.h). La
 * entrada GetAsyncKeyState de la propia IAT de game.exe tambien se engancha.
 *
 * En cualquier otro juego no hace nada y pide a THCrap que lo descargue.
 * TOUHOU_SHIM_LOG=1 escribe touhou_keystate.log junto al ejecutable.
 */

#include <windows.h>
#include <stdarg.h>
#include <stdio.h>
#include <string.h>

#include "keystate_map.h"

#define KEYSTATE_PLUGIN_VERSION 2

typedef SHORT (WINAPI *PFN_GetAsyncKeyState)(int);
typedef SHORT (WINAPI *PFN_GetKeyState)(int);
typedef BOOL (WINAPI *PFN_GetKeyboardState)(PBYTE);
typedef FARPROC (WINAPI *PFN_GetProcAddress)(HMODULE, LPCSTR);

static PFN_GetAsyncKeyState g_real = NULL;
static PFN_GetKeyState g_real_keystate = NULL;
static PFN_GetKeyboardState g_real_keyboard = NULL;
static PFN_GetProcAddress g_real_gpa = NULL;
static uint8_t g_targets[KEYSTATE_MAP_COUNT];
static volatile LONG g_logged_async = 0;
static volatile LONG g_logged_key = 0;
static volatile LONG g_logged_board = 0;
static char g_game_dir[MAX_PATH];
static FILE *g_log = NULL;

static void log_line(const char *fmt, ...)
{
    va_list ap;
    if (g_log == NULL) {
        return;
    }
    va_start(ap, fmt);
    vfprintf(g_log, fmt, ap);
    va_end(ap);
    fputc('\n', g_log);
    fflush(g_log);
}

static void init_paths_and_log(void)
{
    char exe[MAX_PATH];
    char log_path[MAX_PATH];
    char env[8];
    char *slash;
    DWORD n = GetModuleFileNameA(NULL, exe, MAX_PATH);

    g_game_dir[0] = 0;
    if (n > 0 && n < MAX_PATH) {
        lstrcpynA(g_game_dir, exe, MAX_PATH);
        slash = strrchr(g_game_dir, '\\');
        if (slash != NULL) {
            *slash = 0;
        }
    }

    if (GetEnvironmentVariableA("TOUHOU_SHIM_LOG", env, sizeof(env)) > 0 &&
        g_game_dir[0] != 0) {
        _snprintf(log_path, sizeof(log_path), "%s\\touhou_keystate.log", g_game_dir);
        log_path[sizeof(log_path) - 1] = 0;
        g_log = fopen(log_path, "a");
    }
}

/* Solo TH17.5: su ejecutable es game.exe y junto a el estan data.cga/cgb. */
static BOOL is_th175(void)
{
    char path[MAX_PATH];
    char exe[MAX_PATH];
    const char *base;
    DWORD n = GetModuleFileNameA(NULL, exe, MAX_PATH);

    if (n == 0 || n >= MAX_PATH || g_game_dir[0] == 0) {
        return FALSE;
    }
    base = strrchr(exe, '\\');
    base = base != NULL ? base + 1 : exe;
    if (lstrcmpiA(base, "game.exe") != 0) {
        return FALSE;
    }
    _snprintf(path, sizeof(path), "%s\\data.cga", g_game_dir);
    path[sizeof(path) - 1] = 0;
    return GetFileAttributesA(path) != INVALID_FILE_ATTRIBUTES;
}

static void load_targets(void)
{
    char path[MAX_PATH];
    uint8_t data[256];
    DWORD read = 0;
    HANDLE f;

    _snprintf(path, sizeof(path), "%s\\system.dat", g_game_dir);
    path[sizeof(path) - 1] = 0;
    f = CreateFileA(path, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL,
                    OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
    if (f != INVALID_HANDLE_VALUE) {
        if (!ReadFile(f, data, sizeof(data), &read, NULL)) {
            read = 0;
        }
        CloseHandle(f);
    }
    keystate_targets_from_system_dat(read > 0 ? data : NULL, read, g_targets);
    log_line("system.dat=%lu bytes destinos=%02X %02X %02X %02X %02X %02X %02X",
             (unsigned long)read, g_targets[0], g_targets[1], g_targets[2],
             g_targets[3], g_targets[4], g_targets[5], g_targets[6]);
}

static short real_state(int vk)
{
    return g_real != NULL ? g_real(vk) : 0;
}

static short real_keystate(int vk)
{
    return g_real_keystate != NULL ? g_real_keystate(vk) : 0;
}

static SHORT WINAPI keystate_hook(int vk)
{
    if (InterlockedExchange(&g_logged_async, 1) == 0) {
        log_line("primera llamada a GetAsyncKeyState (vk=0x%02X)", vk);
    }
    return keystate_query(vk, g_targets, real_state);
}

static SHORT WINAPI getkeystate_hook(int vk)
{
    if (InterlockedExchange(&g_logged_key, 1) == 0) {
        log_line("primera llamada a GetKeyState (vk=0x%02X)", vk);
    }
    return keystate_query(vk, g_targets, real_keystate);
}

static BOOL WINAPI getkeyboardstate_hook(PBYTE keys)
{
    BOOL ok;
    if (InterlockedExchange(&g_logged_board, 1) == 0) {
        log_line("primera llamada a GetKeyboardState");
    }
    ok = g_real_keyboard != NULL ? g_real_keyboard(keys) : FALSE;
    if (ok && keys != NULL) {
        keystate_merge_keyboard(keys, g_targets);
    }
    return ok;
}

/* El juego real (mapeado desde data.cga) resuelve aqui sus importaciones. */
static FARPROC WINAPI getprocaddress_hook(HMODULE module, LPCSTR name)
{
    FARPROC proc = g_real_gpa != NULL ? g_real_gpa(module, name) : NULL;

    if (proc == NULL || name == NULL || ((ULONG_PTR)name >> 16) == 0) {
        return proc; /* error u ordinal: sin cambios */
    }
    if (strcmp(name, "GetAsyncKeyState") == 0) {
        if (g_real == NULL) {
            g_real = (PFN_GetAsyncKeyState)(void *)proc;
        }
        log_line("GetProcAddress(GetAsyncKeyState) -> traducido");
        return (FARPROC)(void *)&keystate_hook;
    }
    if (strcmp(name, "GetKeyState") == 0) {
        if (g_real_keystate == NULL) {
            g_real_keystate = (PFN_GetKeyState)(void *)proc;
        }
        log_line("GetProcAddress(GetKeyState) -> traducido");
        return (FARPROC)(void *)&getkeystate_hook;
    }
    if (strcmp(name, "GetKeyboardState") == 0) {
        if (g_real_keyboard == NULL) {
            g_real_keyboard = (PFN_GetKeyboardState)(void *)proc;
        }
        log_line("GetProcAddress(GetKeyboardState) -> traducido");
        return (FARPROC)(void *)&getkeyboardstate_hook;
    }
    if (strstr(name, "Key") != NULL || strstr(name, "Input") != NULL ||
        strstr(name, "RawInput") != NULL) {
        log_line("GetProcAddress(%s) (sin traducir)", name);
    }
    return proc;
}

/* Sustituye `func` de `dll` en la IAT de game.exe por `hook`; guarda el
 * original en `*orig` (si aun no lo tenia). */
static BOOL patch_iat(const char *dll_name, const char *func, void *hook, void **orig)
{
    HMODULE exe = GetModuleHandleA(NULL);
    HMODULE dll_module = GetModuleHandleA(dll_name);
    FARPROC target = dll_module != NULL ? GetProcAddress(dll_module, func) : NULL;
    IMAGE_DOS_HEADER *dos = (IMAGE_DOS_HEADER *)exe;
    IMAGE_NT_HEADERS *nt;
    IMAGE_DATA_DIRECTORY dir;
    IMAGE_IMPORT_DESCRIPTOR *imp;
    BOOL patched = FALSE;

    if (exe == NULL || dos->e_magic != IMAGE_DOS_SIGNATURE) {
        return FALSE;
    }
    nt = (IMAGE_NT_HEADERS *)((BYTE *)exe + dos->e_lfanew);
    dir = nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT];
    if (dir.VirtualAddress == 0) {
        return FALSE;
    }

    for (imp = (IMAGE_IMPORT_DESCRIPTOR *)((BYTE *)exe + dir.VirtualAddress);
         imp->Name != 0; ++imp) {
        const char *dll = (const char *)((BYTE *)exe + imp->Name);
        IMAGE_THUNK_DATA *thunk;
        IMAGE_THUNK_DATA *names;

        if (lstrcmpiA(dll, dll_name) != 0) {
            continue;
        }
        thunk = (IMAGE_THUNK_DATA *)((BYTE *)exe + imp->FirstThunk);
        names = imp->OriginalFirstThunk != 0
                    ? (IMAGE_THUNK_DATA *)((BYTE *)exe + imp->OriginalFirstThunk)
                    : NULL;
        for (; thunk->u1.Function != 0; ++thunk) {
            BOOL match = target != NULL && (FARPROC)(ULONG_PTR)thunk->u1.Function == target;
            if (!match && names != NULL && !IMAGE_SNAP_BY_ORDINAL(names->u1.Ordinal)) {
                IMAGE_IMPORT_BY_NAME *by_name =
                    (IMAGE_IMPORT_BY_NAME *)((BYTE *)exe + names->u1.AddressOfData);
                match = strcmp((const char *)by_name->Name, func) == 0;
            }
            if (match) {
                DWORD old = 0;
                DWORD ignored = 0;
                if (VirtualProtect(&thunk->u1.Function, sizeof(thunk->u1.Function),
                                   PAGE_READWRITE, &old)) {
                    if (*orig == NULL) {
                        *orig = (void *)(ULONG_PTR)thunk->u1.Function;
                    }
                    thunk->u1.Function = (ULONG_PTR)hook;
                    VirtualProtect(&thunk->u1.Function, sizeof(thunk->u1.Function),
                                   old, &ignored);
                    patched = TRUE;
                }
            }
            if (names != NULL) {
                ++names;
            }
        }
    }
    return patched;
}

/* Contrato de THCrap: 0 mantiene el plugin cargado; otro valor lo descarga. */
__declspec(dllexport) int __cdecl thcrap_plugin_init(void)
{
    init_paths_and_log();
    if (!is_th175()) {
        log_line("no es TH17.5: plugin inactivo");
        return 1;
    }
    load_targets();
    {
        BOOL async = patch_iat("user32.dll", "GetAsyncKeyState",
                               (void *)&keystate_hook, (void **)&g_real);
        BOOL gpa = patch_iat("kernel32.dll", "GetProcAddress",
                             (void *)&getprocaddress_hook, (void **)&g_real_gpa);
        log_line("IAT de game.exe: GetAsyncKeyState=%d GetProcAddress=%d (v%d)",
                 async ? 1 : 0, gpa ? 1 : 0, KEYSTATE_PLUGIN_VERSION);
        if (!async && !gpa) {
            log_line("nada que enganchar: plugin inactivo");
            return 1;
        }
    }
    return 0;
}

__declspec(dllexport) int __cdecl TouhouKeystateVersion(void)
{
    return KEYSTATE_PLUGIN_VERSION;
}
