/*
 * Prueba de la ruta COM del proxy (th105/th123 crean DirectInput con
 * CoCreateInstance). Reproduce lo que hace COM con una clase cuyo
 * InprocServer32 es "dinput8.dll" sin ruta:
 *   LoadLibrary("dinput8.dll") -> DllGetClassObject -> IClassFactory::
 *   CreateInstance(IID_IDirectInput8A) -> Initialize -> CreateDevice(teclado).
 *
 * Con el argumento "cocreate" usa CoCreateInstance real: comprueba que la
 * clase COM del prefijo (InprocServer32 = "dinput8.dll") carga el proxy.
 *
 * Pasa si GetDeviceState del teclado apunta dentro del proxy (enganchado) y
 * el teclado responde S_OK a SetDataFormat.
 */

#define DIRECTINPUT_VERSION 0x0800

#include <windows.h>
#include <dinput.h>
#include <stdio.h>
#include <string.h>

typedef HRESULT (WINAPI *PFN_DllGetClassObject)(REFCLSID, REFIID, LPVOID *);
typedef int (WINAPI *PFN_TouhouShimVersion)(void);

static BOOL inside_module(HMODULE mod, void *addr)
{
    MEMORY_BASIC_INFORMATION mbi;
    if (VirtualQuery(addr, &mbi, sizeof(mbi)) == 0) {
        return FALSE;
    }
    return (HMODULE)mbi.AllocationBase == mod;
}

int main(int argc, char **argv)
{
    int use_cocreate = argc > 1 && strcmp(argv[1], "cocreate") == 0;
    HMODULE proxy;
    PFN_DllGetClassObject get_class_object;
    PFN_TouhouShimVersion version;
    IClassFactory *factory = NULL;
    IDirectInput8A *di = NULL;
    IDirectInputDevice8A *kb = NULL;
    HRESULT hr;
    void *state_fn;

    CoInitialize(NULL);

    if (use_cocreate) {
        hr = CoCreateInstance(&CLSID_DirectInput8, NULL, CLSCTX_INPROC_SERVER,
                              &IID_IDirectInput8A, (void **)&di);
        printf("CoCreateInstance: 0x%08lx\n", (unsigned long)hr);
        if (FAILED(hr) || di == NULL) {
            printf("FAIL: CoCreateInstance\n");
            return 1;
        }
        proxy = GetModuleHandleW(L"dinput8.dll");
    } else {
        proxy = LoadLibraryW(L"dinput8.dll");
    }
    if (proxy == NULL) {
        printf("FAIL: no se pudo cargar dinput8.dll\n");
        return 1;
    }
    version = (PFN_TouhouShimVersion)(void *)GetProcAddress(proxy, "TouhouShimVersion");
    if (version == NULL) {
        printf("FAIL: la dinput8.dll cargada no es el proxy\n");
        return 1;
    }
    printf("TouhouShimVersion=%d\n", version());

    if (!use_cocreate) {
        get_class_object = (PFN_DllGetClassObject)(void *)GetProcAddress(proxy, "DllGetClassObject");
        if (get_class_object == NULL) {
            printf("FAIL: el proxy no exporta DllGetClassObject\n");
            return 1;
        }

        hr = get_class_object(&CLSID_DirectInput8, &IID_IClassFactory, (void **)&factory);
        printf("DllGetClassObject: 0x%08lx\n", (unsigned long)hr);
        if (FAILED(hr) || factory == NULL) {
            printf("FAIL: DllGetClassObject\n");
            return 1;
        }

        hr = factory->lpVtbl->CreateInstance(factory, NULL, &IID_IDirectInput8A, (void **)&di);
        printf("CreateInstance: 0x%08lx\n", (unsigned long)hr);
        if (FAILED(hr) || di == NULL) {
            printf("FAIL: CreateInstance\n");
            return 1;
        }
    }

    hr = di->lpVtbl->Initialize(di, GetModuleHandleW(NULL), DIRECTINPUT_VERSION);
    printf("Initialize: 0x%08lx\n", (unsigned long)hr);
    if (FAILED(hr)) {
        printf("FAIL: Initialize\n");
        return 1;
    }

    hr = di->lpVtbl->CreateDevice(di, &GUID_SysKeyboard, &kb, NULL);
    printf("CreateDevice(teclado): 0x%08lx\n", (unsigned long)hr);
    if (FAILED(hr) || kb == NULL) {
        printf("FAIL: CreateDevice\n");
        return 1;
    }

    hr = kb->lpVtbl->SetDataFormat(kb, &c_dfDIKeyboard);
    printf("SetDataFormat: 0x%08lx\n", (unsigned long)hr);
    if (FAILED(hr)) {
        printf("FAIL: SetDataFormat\n");
        return 1;
    }

    state_fn = (void *)kb->lpVtbl->GetDeviceState;
    if (!inside_module(proxy, state_fn)) {
        printf("FAIL: GetDeviceState del teclado no esta enganchado por el proxy\n");
        return 1;
    }
    printf("GetDeviceState enganchado por el proxy\n");

    kb->lpVtbl->Release(kb);
    di->lpVtbl->Release(di);
    if (factory != NULL) {
        factory->lpVtbl->Release(factory);
    }
    CoUninitialize();
    printf("OK\n");
    return 0;
}
