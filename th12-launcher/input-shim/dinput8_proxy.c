/*
 * Proxy de dinput8.dll para th135 (32 bits).
 *
 * Dos rutas de entrada:
 *   - DirectInput8Create (th135, th145, th155, th09...): import directo.
 *   - DllGetClassObject (th105, th123): el juego crea DirectInput por COM
 *     (CoCreateInstance). El launcher apunta la clase COM a "dinput8.dll" sin
 *     ruta, asi que COM carga este proxy desde la carpeta del juego.
 * En ambos casos este proxy:
 *   1. carga perezosamente la dinput8 real desde System32,
 *   2. delega DirectInput8Create en ella,
 *   3. parchea in-place la vtable del IDirectInput8 devuelto para interceptar
 *      CreateDevice, y solo en dispositivos de teclado parchea Release y
 *      GetDeviceState,
 *   4. traduce el snapshot de teclado (256 bytes) con translate.c,
 *   5. decide por INSTANCIA (no por vtable) si un dispositivo es teclado.
 *
 * No se implementa un wrapper COM completo: solo se reemplazan slots de la
 * vtable. Suficiente y mucho mas pequeno para las necesidades de th135.
 */

#define DIRECTINPUT_VERSION 0x0800

#include <windows.h>
#include <dinput.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "translate.h"

/* Indices de la vtable COM (IUnknown ocupa 0..2). */
#define IDI8_CREATEDEVICE_INDEX      3u
#define IDI8DEV_RELEASE_INDEX        2u
#define IDI8DEV_GETDEVICESTATE_IX    9u
#define IDI8DEV_GETDEVICEINFO_IX    15u

#define MAX_VTABLES 16
#define MAX_DEVICES 32

typedef HRESULT (WINAPI *PFN_DirectInput8Create)(HINSTANCE, DWORD, REFIID,
                                                 LPVOID *, LPUNKNOWN);
typedef HRESULT (WINAPI *PFN_CreateDevice)(IDirectInput8A *, REFGUID,
                                           LPDIRECTINPUTDEVICE8A *, LPUNKNOWN);
typedef HRESULT (WINAPI *PFN_GetDeviceState)(IDirectInputDevice8A *, DWORD,
                                             LPVOID);
typedef HRESULT (WINAPI *PFN_GetDeviceInfo)(IDirectInputDevice8A *,
                                            LPDIDEVICEINSTANCEA);
typedef ULONG (WINAPI *PFN_Release)(IDirectInputDevice8A *);
typedef HRESULT (WINAPI *PFN_DllGetClassObject)(REFCLSID, REFIID, LPVOID *);
typedef HRESULT (WINAPI *PFN_CF_CreateInstance)(IClassFactory *, IUnknown *,
                                                REFIID, void **);

/* IClassFactory: IUnknown 0..2, CreateInstance 3. */
#define ICF_CREATEINSTANCE_INDEX     3u

typedef struct {
    void **vtable;
    void *orig_createdevice;
    void *orig_getdevicestate;
    void *orig_release;
} VTABLE_ENTRY;

/* Control por INSTANCIA: la vtable puede compartirse entre teclado y raton,
 * asi que el flag por vtable no basta para decidir si hay que traducir. */
typedef struct {
    void *device;
    BOOL is_keyboard;
} DEVICE_ENTRY;

static VTABLE_ENTRY g_vtables[MAX_VTABLES];
static DEVICE_ENTRY g_devices[MAX_DEVICES];
static CRITICAL_SECTION g_lock;
static volatile LONG g_lock_ready = 0;

static HMODULE g_real_module = NULL;
static PFN_DirectInput8Create g_real_create = NULL;
static PFN_DllGetClassObject g_real_get_class_object = NULL;
/* CreateInstance original de la fabrica COM real (ruta CoCreateInstance). */
static void **g_cf_vtable = NULL;
static PFN_CF_CreateInstance g_orig_cf_create = NULL;

/* ------------------------------------------------------------------ */
/* Mapa configurable (INI) y log de diagnostico                        */
/* ------------------------------------------------------------------ */

#define SHIM_VERSION        2
#define SHIM_MAP_COUNT      10
#define SHIM_LOG_TICK_EVERY 300
#define SHIM_INI_VALUE_MAX  256

/*
 * Las teclas "modernas" son fijas (son las que el usuario pulsa). Lo que se
 * puede configurar es el destino de cada una. Los valores por defecto son el
 * mapa histórico de th135.
 */
typedef struct {
    const WCHAR *name;
    uint8_t modern;
    uint8_t default_target;
} MAP_SPEC;

static const MAP_SPEC g_map_specs[SHIM_MAP_COUNT] = {
    { L"W", 0x11, 0xC8 }, /* -> UP    */
    { L"A", 0x1E, 0xCB }, /* -> LEFT  */
    { L"S", 0x1F, 0xD0 }, /* -> DOWN  */
    { L"D", 0x20, 0xCD }, /* -> RIGHT */
    { L"J", 0x24, 0x2C }, /* -> Z     */
    { L"K", 0x25, 0x2D }, /* -> X     */
    { L"L", 0x26, 0x2E }, /* -> C     */
    { L"U", 0x16, 0x1E }, /* -> A     */
    { L"I", 0x17, 0x1F }, /* -> S     */
    { L"O", 0x18, 0x20 }  /* -> D     */
};

static TouhouKeyPair g_map[SHIM_MAP_COUNT];
static WCHAR g_dll_dir[MAX_PATH];
static WCHAR g_ini_path[MAX_PATH];
static WCHAR g_log_path[MAX_PATH];
static BOOL g_config_loaded = FALSE;
static BOOL g_log_enabled = FALSE;
static HANDLE g_log_file = INVALID_HANDLE_VALUE;
static CRITICAL_SECTION g_log_lock;
static volatile LONG g_log_lock_ready = 0;
static volatile LONG g_state_calls = 0;

static void ensure_log_lock(void)
{
    LONG state = InterlockedCompareExchange(&g_log_lock_ready, 1, 0);
    if (state == 0) {
        InitializeCriticalSection(&g_log_lock);
        InterlockedExchange(&g_log_lock_ready, 2);
    } else {
        while (InterlockedCompareExchange(&g_log_lock_ready, 2, 2) != 2) {
            Sleep(0);
        }
    }
}

static void copy_wstr(WCHAR *dst, size_t cap, const WCHAR *src)
{
    size_t i = 0;
    if (cap == 0) {
        return;
    }
    if (src != NULL) {
        while (src[i] != 0 && i + 1 < cap) {
            dst[i] = src[i];
            ++i;
        }
    }
    dst[i] = 0;
}

static void make_path(WCHAR out[MAX_PATH], const WCHAR *dir, const WCHAR *name)
{
    size_t i = 0;
    size_t j = 0;

    out[0] = 0;
    if (dir != NULL) {
        while (dir[i] != 0 && i + 1 < (size_t)MAX_PATH) {
            out[i] = dir[i];
            ++i;
        }
    }
    if (i > 0 && i + 1 < (size_t)MAX_PATH) {
        out[i] = L'\\';
        ++i;
    }
    while (name[j] != 0 && i + 1 < (size_t)MAX_PATH) {
        out[i] = name[j];
        ++i;
        ++j;
    }
    out[i] = 0;
}

/* Convierte una ruta ancha a ASCII para el log sin depender del formato
 * %ls de la CRT (varía entre msvcrt y Wine). */
static void to_ascii(const WCHAR *in, char *out, size_t cap)
{
    int n;
    if (out == NULL || cap == 0) {
        return;
    }
    if (in == NULL || in[0] == 0) {
        out[0] = 0;
        return;
    }
    n = WideCharToMultiByte(CP_ACP, 0, in, -1, out, (int)cap, NULL, NULL);
    if (n <= 0) {
        out[0] = 0;
    } else {
        out[cap - 1] = 0;
    }
}

static void init_dll_paths(void)
{
    WCHAR module_path[MAX_PATH];
    HMODULE self = NULL;
    DWORD len;
    DWORD i;
    DWORD cut = 0;

    if (g_dll_dir[0] != 0) {
        return;
    }
    if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                                GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                            (LPCWSTR)(const void *)&g_dll_dir, &self) ||
        self == NULL) {
        return;
    }
    len = GetModuleFileNameW(self, module_path, (DWORD)MAX_PATH);
    if (len == 0 || len >= (DWORD)MAX_PATH) {
        return;
    }
    for (i = 0; i < len; ++i) {
        if (module_path[i] == L'\\' || module_path[i] == L'/') {
            cut = i;
        }
    }
    module_path[cut] = 0;
    copy_wstr(g_dll_dir, sizeof(g_dll_dir) / sizeof(g_dll_dir[0]),
              module_path);
    make_path(g_ini_path, g_dll_dir, L"touhou_input_shim.ini");
}

static void init_logging(void)
{
    WCHAR env[1024];
    DWORD n;

    g_log_enabled = FALSE;
    g_log_path[0] = 0;

    n = GetEnvironmentVariableW(L"TOUHOU_SHIM_LOG", env,
                                (DWORD)(sizeof(env) / sizeof(env[0])));
    if (n == 0 || n >= (DWORD)(sizeof(env) / sizeof(env[0]))) {
        return;
    }

    g_log_enabled = TRUE;
    if (env[0] == L'1' && env[1] == 0) {
        make_path(g_log_path, g_dll_dir, L"touhou_input_shim.log");
    } else {
        copy_wstr(g_log_path, sizeof(g_log_path) / sizeof(g_log_path[0]), env);
    }
    if (g_log_path[0] == 0) {
        g_log_enabled = FALSE;
    }
}

static void log_line(const char *fmt, ...)
{
    char body[512];
    char line[640];
    va_list ap;
    DWORD tick;
    DWORD written = 0;
    size_t len;

    if (!g_log_enabled) {
        return;
    }

    ensure_log_lock();
    EnterCriticalSection(&g_log_lock);

    if (g_log_file == INVALID_HANDLE_VALUE && g_log_path[0] != 0) {
        g_log_file = CreateFileW(g_log_path, FILE_APPEND_DATA,
                                 FILE_SHARE_READ | FILE_SHARE_WRITE, NULL,
                                 OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    }

    if (g_log_file != INVALID_HANDLE_VALUE) {
        va_start(ap, fmt);
        vsnprintf(body, sizeof(body), fmt, ap);
        va_end(ap);
        body[sizeof(body) - 1] = 0;

        tick = GetTickCount();
        snprintf(line, sizeof(line), "[%lu] %s\r\n", (unsigned long)tick,
                 body);
        line[sizeof(line) - 1] = 0;

        len = strlen(line);
        WriteFile(g_log_file, line, (DWORD)len, &written, NULL);
    }

    LeaveCriticalSection(&g_log_lock);
}

/* Acepta "0x2F" (y, por tolerancia, "2F"). Devuelve FALSE si no es un byte
 * hexadecimal válido. */
static BOOL parse_hex_u8(const WCHAR *text, uint8_t *out)
{
    const WCHAR *s = text;
    unsigned long value = 0;
    int digits = 0;
    int d;

    while (*s == L' ' || *s == L'\t') {
        ++s;
    }
    if (s[0] == L'0' && (s[1] == L'x' || s[1] == L'X')) {
        s += 2;
    }
    for (;;) {
        if (*s >= L'0' && *s <= L'9') {
            d = (int)(*s - L'0');
        } else if (*s >= L'a' && *s <= L'f') {
            d = (int)(*s - L'a') + 10;
        } else if (*s >= L'A' && *s <= L'F') {
            d = (int)(*s - L'A') + 10;
        } else {
            break;
        }
        value = value * 16u + (unsigned long)d;
        if (value > 0xFFu) {
            return FALSE;
        }
        ++digits;
        ++s;
    }
    while (*s == L' ' || *s == L'\t') {
        ++s;
    }
    if (digits == 0 || *s != 0) {
        return FALSE;
    }
    *out = (uint8_t)value;
    return TRUE;
}

/* Se llama una sola vez, bajo g_lock, en el primer DirectInput8Create. */
static void load_config_locked(void)
{
    char dir_a[1024];
    char ini_a[1024];
    char log_a[1024];
    WCHAR value[SHIM_INI_VALUE_MAX];
    DWORD value_len;
    DWORD attrs;
    int ini_exists;
    size_t i;

    init_dll_paths();
    init_logging();

    to_ascii(g_dll_dir, dir_a, sizeof(dir_a));
    to_ascii(g_ini_path, ini_a, sizeof(ini_a));
    to_ascii(g_log_path, log_a, sizeof(log_a));

    log_line("input-shim version=%d", SHIM_VERSION);
    log_line("dll_dir=%s", dir_a[0] != 0 ? dir_a : "(unknown)");

    ini_exists = 0;
    if (g_ini_path[0] != 0) {
        attrs = GetFileAttributesW(g_ini_path);
        if (attrs != INVALID_FILE_ATTRIBUTES &&
            (attrs & FILE_ATTRIBUTE_DIRECTORY) == 0) {
            ini_exists = 1;
        }
    }
    log_line("ini=%s exists=%d", ini_a[0] != 0 ? ini_a : "(none)",
             ini_exists);
    if (g_log_enabled) {
        log_line("log=%s", log_a);
    }

    for (i = 0; i < SHIM_MAP_COUNT; ++i) {
        uint8_t target = g_map_specs[i].default_target;
        char key_a[16];

        to_ascii(g_map_specs[i].name, key_a, sizeof(key_a));

        if (ini_exists) {
            value[0] = 0;
            value_len = GetPrivateProfileStringW(
                L"map", g_map_specs[i].name, L"", value,
                (DWORD)(sizeof(value) / sizeof(value[0])), g_ini_path);
            if (value_len >=
                (DWORD)(sizeof(value) / sizeof(value[0])) - 1u) {
                /* Posible truncación: el valor no cabe entero. Aunque el
                 * prefijo parezca válido, no se acepta. */
                char raw[1024];
                to_ascii(value, raw, sizeof(raw));
                log_line("invalid key=%s value=%s; default=0x%02X",
                         key_a, raw, g_map_specs[i].default_target);
            } else if (value[0] != 0) {
                uint8_t parsed;
                if (parse_hex_u8(value, &parsed)) {
                    target = parsed;
                } else {
                    char raw[1024];
                    to_ascii(value, raw, sizeof(raw));
                    log_line("invalid key=%s value=%s; default=0x%02X",
                             key_a, raw, g_map_specs[i].default_target);
                }
            } else {
                log_line("missing key=%s; default=0x%02X", key_a,
                         g_map_specs[i].default_target);
            }
        }

        g_map[i].modern = g_map_specs[i].modern;
        g_map[i].target = target;
    }

    log_line("pairs=%u", (unsigned int)SHIM_MAP_COUNT);
    for (i = 0; i < SHIM_MAP_COUNT; ++i) {
        char key_a[16];
        to_ascii(g_map_specs[i].name, key_a, sizeof(key_a));
        log_line("%s -> 0x%02X", key_a, g_map[i].target);
    }

    g_config_loaded = TRUE;
}

static void format_guid(const GUID *guid, char *out, size_t cap)
{
    if (out == NULL || cap == 0) {
        return;
    }
    if (guid == NULL) {
        snprintf(out, cap, "NULL");
        return;
    }
    snprintf(out, cap,
             "%08lX-%04X-%04X-%02X%02X-%02X%02X%02X%02X%02X%02X",
             (unsigned long)guid->Data1, (unsigned int)guid->Data2,
             (unsigned int)guid->Data3, (unsigned int)guid->Data4[0],
             (unsigned int)guid->Data4[1], (unsigned int)guid->Data4[2],
             (unsigned int)guid->Data4[3], (unsigned int)guid->Data4[4],
             (unsigned int)guid->Data4[5], (unsigned int)guid->Data4[6],
             (unsigned int)guid->Data4[7]);
    out[cap - 1] = 0;
}

/* ------------------------------------------------------------------ */
/* Inicializacion perezosa del lock                                    */
/* ------------------------------------------------------------------ */

static void ensure_lock(void)
{
    LONG state = InterlockedCompareExchange(&g_lock_ready, 1, 0);
    if (state == 0) {
        InitializeCriticalSection(&g_lock);
        InterlockedExchange(&g_lock_ready, 2);
    } else {
        while (InterlockedCompareExchange(&g_lock_ready, 2, 2) != 2) {
            Sleep(0);
        }
    }
}

/* ------------------------------------------------------------------ */
/* Tabla fija de vtables (sin malloc)                                  */
/* ------------------------------------------------------------------ */

static VTABLE_ENTRY *find_entry_locked(void **vtable)
{
    unsigned int i;
    for (i = 0; i < MAX_VTABLES; ++i) {
        if (g_vtables[i].vtable == vtable) {
            return &g_vtables[i];
        }
    }
    return NULL;
}

static VTABLE_ENTRY *find_or_alloc_entry_locked(void **vtable)
{
    VTABLE_ENTRY *entry = find_entry_locked(vtable);
    unsigned int i;

    if (entry != NULL) {
        return entry;
    }
    for (i = 0; i < MAX_VTABLES; ++i) {
        if (g_vtables[i].vtable == NULL) {
            g_vtables[i].vtable = vtable;
            return &g_vtables[i];
        }
    }
    return NULL;
}

/* ------------------------------------------------------------------ */
/* Tabla fija de instancias (sin malloc)                               */
/* ------------------------------------------------------------------ */

static DEVICE_ENTRY *find_device_locked(void *device)
{
    unsigned int i;
    for (i = 0; i < MAX_DEVICES; ++i) {
        if (g_devices[i].device == device) {
            return &g_devices[i];
        }
    }
    return NULL;
}

/* Registra o actualiza una instancia. Devuelve FALSE si la tabla esta llena
 * y la instancia no existia: el llamador debe fallar cerrado (no parchear). */
static BOOL register_device_locked(void *device, BOOL is_keyboard)
{
    DEVICE_ENTRY *slot = find_device_locked(device);
    unsigned int i;

    if (slot != NULL) {
        slot->is_keyboard = is_keyboard;
        return TRUE;
    }
    for (i = 0; i < MAX_DEVICES; ++i) {
        if (g_devices[i].device == NULL) {
            g_devices[i].device = device;
            g_devices[i].is_keyboard = is_keyboard;
            return TRUE;
        }
    }
    return FALSE;
}

static void unregister_device_locked(void *device)
{
    DEVICE_ENTRY *slot = find_device_locked(device);
    if (slot != NULL) {
        slot->device = NULL;
        slot->is_keyboard = FALSE;
    }
}

static BOOL device_is_keyboard_locked(void *device)
{
    DEVICE_ENTRY *slot = find_device_locked(device);
    return (slot != NULL && slot->is_keyboard) ? TRUE : FALSE;
}

/* ------------------------------------------------------------------ */
/* Parcheo de un slot de vtable                                        */
/* ------------------------------------------------------------------ */

static BOOL patch_slot(void **vtable, unsigned int index, void *replacement)
{
    DWORD old_protect = 0;
    DWORD ignored = 0;
    void **slot = &vtable[index];

    if (!VirtualProtect(slot, sizeof(void *), PAGE_EXECUTE_READWRITE,
                        &old_protect)) {
        return FALSE;
    }
    *slot = replacement;
    FlushInstructionCache(GetCurrentProcess(), slot, sizeof(void *));
    VirtualProtect(slot, sizeof(void *), old_protect, &ignored);
    return TRUE;
}

/* ------------------------------------------------------------------ */
/* Carga perezosa de la dinput8 real                                   */
/* ------------------------------------------------------------------ */

static HMODULE load_real_dinput8(void)
{
    static const WCHAR suffix[] = L"\\dinput8.dll";
    WCHAR dir[MAX_PATH];
    WCHAR path[MAX_PATH];
    UINT n;
    size_t len;
    size_t i;

    n = GetSystemDirectoryW(dir, MAX_PATH);
    if (n == 0 || n >= MAX_PATH) {
        return NULL;
    }

    len = (size_t)lstrlenW(dir);
    if (len + (sizeof(suffix) / sizeof(suffix[0])) > MAX_PATH) {
        return NULL;
    }
    for (i = 0; i < len; ++i) {
        path[i] = dir[i];
    }
    for (i = 0; i < sizeof(suffix) / sizeof(suffix[0]); ++i) {
        path[len + i] = suffix[i]; /* incluye el NUL */
    }

    return LoadLibraryW(path);
}

/* ------------------------------------------------------------------ */
/* Hooks                                                               */
/* ------------------------------------------------------------------ */

static void patch_device(IDirectInputDevice8A *dev);
static HMODULE ensure_real_locked(void);

static HRESULT WINAPI Hook_GetDeviceState(IDirectInputDevice8A *self,
                                          DWORD cbData, LPVOID lpvData)
{
    PFN_GetDeviceState orig = NULL;
    VTABLE_ENTRY *entry;
    HRESULT hr;
    uint8_t tmp[256];
    BOOL is_keyboard = FALSE;
    BOOL translated = FALSE;
    TouhouKeyPair pairs[SHIM_MAP_COUNT];
    LONG call_no;
    BOOL should_log;

    call_no = InterlockedIncrement(&g_state_calls);
    should_log = (call_no <= 5) ||
                 (call_no % SHIM_LOG_TICK_EVERY == 0) ? TRUE : FALSE;

    ensure_lock();
    EnterCriticalSection(&g_lock);
    entry = find_entry_locked(*(void ***)self);
    if (entry != NULL) {
        orig = (PFN_GetDeviceState)entry->orig_getdevicestate;
    }
    /* La vtable puede ser compartida: manda el flag de ESTA instancia. */
    is_keyboard = device_is_keyboard_locked(self);
    memcpy(pairs, g_map, sizeof(pairs));
    LeaveCriticalSection(&g_lock);

    if (orig == NULL) {
        if (should_log) {
            log_line("GetDeviceState call=%ld cbData=%lu keyboard=%d "
                     "translated=0 hr=orig-missing",
                     (long)call_no, (unsigned long)cbData,
                     is_keyboard ? 1 : 0);
        }
        return E_FAIL;
    }

    hr = orig(self, cbData, lpvData);
    if (SUCCEEDED(hr) && is_keyboard && lpvData != NULL && cbData >= 256u) {
        /* Buffer separado: no dependemos de que translate.c soporte alias,
         * aunque ya lo hace. */
        memcpy(tmp, lpvData, 256);
        touhou_translate_keyboard_custom(tmp, (uint8_t *)lpvData, pairs,
                                         SHIM_MAP_COUNT);
        translated = TRUE;
    }

    if (should_log) {
        log_line("GetDeviceState call=%ld cbData=%lu keyboard=%d "
                 "translated=%d hr=0x%08lX",
                 (long)call_no, (unsigned long)cbData, is_keyboard ? 1 : 0,
                 translated ? 1 : 0, (unsigned long)hr);
    }
    return hr;
}

static ULONG WINAPI Hook_Release(IDirectInputDevice8A *self)
{
    PFN_Release orig = NULL;
    VTABLE_ENTRY *entry;
    ULONG refs;

    ensure_lock();
    EnterCriticalSection(&g_lock);
    entry = find_entry_locked(*(void ***)self);
    if (entry != NULL) {
        orig = (PFN_Release)entry->orig_release;
    }
    LeaveCriticalSection(&g_lock);

    if (orig == NULL) {
        return 0; /* no deberia ocurrir: el slot se parcheo con exito */
    }

    refs = orig(self);
    if (refs == 0) {
        /* Liberada: elimina la instancia para no dejar punteros obsoletos. */
        EnterCriticalSection(&g_lock);
        unregister_device_locked(self);
        LeaveCriticalSection(&g_lock);
    }
    return refs;
}

/* Solo se instalan hooks para dispositivos de teclado. Mandos, joysticks,
 * ratones, etc. no se registran como teclado ni se parchean por su cuenta.
 * Aunque la vtable sea compartida, Hook_GetDeviceState consulta el flag de la
 * instancia concreta, por lo que esos dispositivos nunca se traducen. */
static void patch_device(IDirectInputDevice8A *dev)
{
    void **vtable = *(void ***)dev;
    VTABLE_ENTRY *entry;

    ensure_lock();
    EnterCriticalSection(&g_lock);
    entry = find_or_alloc_entry_locked(vtable);
    if (entry != NULL) {
        if (entry->orig_getdevicestate == NULL) {
            void *orig = vtable[IDI8DEV_GETDEVICESTATE_IX];
            if (patch_slot(vtable, IDI8DEV_GETDEVICESTATE_IX,
                           (void *)&Hook_GetDeviceState)) {
                entry->orig_getdevicestate = orig;
            }
        }
        if (entry->orig_release == NULL) {
            void *orig = vtable[IDI8DEV_RELEASE_INDEX];
            if (patch_slot(vtable, IDI8DEV_RELEASE_INDEX,
                           (void *)&Hook_Release)) {
                entry->orig_release = orig;
            }
        }
    }
    LeaveCriticalSection(&g_lock);
}

static HRESULT WINAPI Hook_CreateDevice(IDirectInput8A *self, REFGUID rguid,
                                        LPDIRECTINPUTDEVICE8A *out,
                                        LPUNKNOWN outer)
{
    PFN_CreateDevice orig = NULL;
    VTABLE_ENTRY *entry;
    HRESULT hr;
    char guid_a[64];
    int is_keyboard = 0;
    BOOL registered = FALSE;

    ensure_lock();
    EnterCriticalSection(&g_lock);
    entry = find_entry_locked(*(void ***)self);
    if (entry != NULL) {
        orig = (PFN_CreateDevice)entry->orig_createdevice;
    }
    LeaveCriticalSection(&g_lock);

    if (orig == NULL) {
        format_guid(rguid, guid_a, sizeof(guid_a));
        log_line("CreateDevice guid=%s hr=orig-missing", guid_a);
        return E_FAIL;
    }

    hr = orig(self, rguid, out, outer);
    if (SUCCEEDED(hr) && out != NULL && *out != NULL) {
        IDirectInputDevice8A *dev = *out;
        PFN_GetDeviceInfo get_info =
            (PFN_GetDeviceInfo)(*(void ***)dev)[IDI8DEV_GETDEVICEINFO_IX];

        /* Fuente principal: el tipo real que reporta DirectInput. */
        if (get_info != NULL) {
            DIDEVICEINSTANCEA info;
            ZeroMemory(&info, sizeof(info));
            info.dwSize = sizeof(info);
            if (SUCCEEDED(get_info(dev, &info)) &&
                (info.dwDevType & 0xFFu) == DI8DEVTYPE_KEYBOARD) {
                is_keyboard = 1;
            }
        }

        /* Respaldo: GUID_SysKeyboard, por si GetDeviceInfo no esta
         * disponible en alguna implementacion. */
        if (!is_keyboard && rguid != NULL &&
            IsEqualGUID(rguid, &GUID_SysKeyboard)) {
            is_keyboard = 1;
        }

        /* Solo los teclados ocupan entradas de g_devices. Los ratones y
         * joysticks no se registran ni se parchean. El registro ocurre ANTES
         * de tocar la vtable y, si falla, no se parchea (fail-closed). */
        if (is_keyboard) {
            EnterCriticalSection(&g_lock);
            registered = register_device_locked(dev, TRUE);
            LeaveCriticalSection(&g_lock);

            if (registered) {
                patch_device(dev);
            }
        }
    }

    format_guid(rguid, guid_a, sizeof(guid_a));
    log_line("CreateDevice guid=%s hr=0x%08lX keyboard=%d registered=%d",
             guid_a, (unsigned long)hr, is_keyboard,
             registered ? 1 : 0);
    return hr;
}

static void patch_idirectinput8(IDirectInput8A *di)
{
    void **vtable = *(void ***)di;
    VTABLE_ENTRY *entry;

    ensure_lock();
    EnterCriticalSection(&g_lock);
    entry = find_or_alloc_entry_locked(vtable);
    if (entry != NULL && entry->orig_createdevice == NULL) {
        void *orig = vtable[IDI8_CREATEDEVICE_INDEX];
        if (patch_slot(vtable, IDI8_CREATEDEVICE_INDEX,
                       (void *)&Hook_CreateDevice)) {
            entry->orig_createdevice = orig;
        }
    }
    LeaveCriticalSection(&g_lock);
}

/* ------------------------------------------------------------------ */
/* Exports                                                             */
/* ------------------------------------------------------------------ */

HRESULT WINAPI DirectInput8Create(HINSTANCE hinst, DWORD dwVersion,
                                  REFIID riidltf, LPVOID *ppvOut,
                                  LPUNKNOWN punkOuter)
{
    PFN_DirectInput8Create real = NULL;
    HRESULT hr;

    ensure_lock();
    EnterCriticalSection(&g_lock);
    if (g_real_create == NULL) {
        if (ensure_real_locked() != NULL) {
            g_real_create = (PFN_DirectInput8Create)(void *)GetProcAddress(
                g_real_module, "DirectInput8Create");
        }
    }
    real = g_real_create;
    LeaveCriticalSection(&g_lock);

    if (real == NULL) {
        log_line("DirectInput8Create: no real dinput8.dll");
        return E_FAIL;
    }

    hr = real(hinst, dwVersion, riidltf, ppvOut, punkOuter);
    log_line("DirectInput8Create hr=0x%08lX", (unsigned long)hr);
    if (SUCCEEDED(hr) && ppvOut != NULL && *ppvOut != NULL &&
        riidltf != NULL &&
        (IsEqualIID(riidltf, &IID_IDirectInput8A) ||
         IsEqualIID(riidltf, &IID_IDirectInput8W))) {
        patch_idirectinput8((IDirectInput8A *)*ppvOut);
    }
    return hr;
}

/* Asegura INI y dinput8 real cargados. Devuelve el modulo real o NULL. */
static HMODULE ensure_real_locked(void)
{
    if (!g_config_loaded) {
        load_config_locked();
    }
    if (g_real_module == NULL) {
        g_real_module = load_real_dinput8();
    }
    return g_real_module;
}

static HRESULT WINAPI Hook_CF_CreateInstance(IClassFactory *self,
                                             IUnknown *outer, REFIID riid,
                                             void **ppv)
{
    PFN_CF_CreateInstance orig;
    HRESULT hr;

    ensure_lock();
    EnterCriticalSection(&g_lock);
    orig = g_orig_cf_create;
    LeaveCriticalSection(&g_lock);

    if (orig == NULL) {
        log_line("ClassFactory::CreateInstance hr=orig-missing");
        return E_FAIL;
    }

    hr = orig(self, outer, riid, ppv);
    log_line("ClassFactory::CreateInstance hr=0x%08lX", (unsigned long)hr);
    if (SUCCEEDED(hr) && ppv != NULL && *ppv != NULL && riid != NULL &&
        (IsEqualIID(riid, &IID_IDirectInput8A) ||
         IsEqualIID(riid, &IID_IDirectInput8W))) {
        patch_idirectinput8((IDirectInput8A *)*ppv);
    }
    return hr;
}

/* Ruta COM: delega en la dinput8 real y engancha CreateInstance de su
 * fabrica para parchear el IDirectInput8 que devuelve. */
HRESULT WINAPI DllGetClassObject(REFCLSID rclsid, REFIID riid, LPVOID *ppv)
{
    PFN_DllGetClassObject real = NULL;
    HRESULT hr;

    ensure_lock();
    EnterCriticalSection(&g_lock);
    if (g_real_get_class_object == NULL && ensure_real_locked() != NULL) {
        g_real_get_class_object = (PFN_DllGetClassObject)(void *)GetProcAddress(
            g_real_module, "DllGetClassObject");
    }
    real = g_real_get_class_object;
    LeaveCriticalSection(&g_lock);

    if (real == NULL) {
        log_line("DllGetClassObject: no real dinput8.dll");
        return CLASS_E_CLASSNOTAVAILABLE;
    }

    hr = real(rclsid, riid, ppv);
    log_line("DllGetClassObject hr=0x%08lX", (unsigned long)hr);
    if (SUCCEEDED(hr) && ppv != NULL && *ppv != NULL && riid != NULL &&
        IsEqualIID(riid, &IID_IClassFactory)) {
        void **vtable = *(void ***)*ppv;

        EnterCriticalSection(&g_lock);
        if (g_cf_vtable == NULL) {
            void *orig = vtable[ICF_CREATEINSTANCE_INDEX];
            if (patch_slot(vtable, ICF_CREATEINSTANCE_INDEX,
                           (void *)&Hook_CF_CreateInstance)) {
                g_cf_vtable = vtable;
                g_orig_cf_create = (PFN_CF_CreateInstance)orig;
            }
        }
        LeaveCriticalSection(&g_lock);
    }
    return hr;
}

/* El proxy guarda punteros a la dinput8 real y a vtables parcheadas: nunca
 * debe descargarse mientras el proceso vive. */
HRESULT WINAPI DllCanUnloadNow(void)
{
    return S_FALSE;
}

int WINAPI TouhouShimVersion(void)
{
    return SHIM_VERSION;
}

/* ------------------------------------------------------------------ */
/* DllMain: sin cargas (evita el loader lock)                          */
/* ------------------------------------------------------------------ */

BOOL WINAPI DllMain(HINSTANCE hinstDLL, DWORD fdwReason, LPVOID lpvReserved)
{
    (void)lpvReserved;
    if (fdwReason == DLL_PROCESS_ATTACH) {
        DisableThreadLibraryCalls(hinstDLL);
    }
    return TRUE;
}
