/*
 * Prueba de carga del proxy dinput8.dll bajo Wine/Windows.
 *
 * Confirma que:
 *   - dinput8.dll cargada es NUESTRA (TouhouShimVersion presente y == 1),
 *   - DirectInput8Create real responde S_OK,
 *   - CreateDevice(GUID_SysKeyboard) responde S_OK,
 *   - SetDataFormat(c_dfDIKeyboard) responde S_OK.
 * CooperativeLevel/Acquire/GetDeviceState se informan pero no hacen fallar
 * la prueba (dependen del entorno).
 */

#define DIRECTINPUT_VERSION 0x0800

#include <windows.h>
#include <dinput.h>
#include <stdio.h>
#include <string.h>

typedef int (WINAPI *PFN_TouhouShimVersion)(void);

int main(void)
{
    HMODULE self = GetModuleHandleW(NULL);
    HMODULE mod;
    PFN_TouhouShimVersion version;
    IDirectInput8A *di = NULL;
    IDirectInputDevice8A *kb = NULL;
    IDirectInputDevice8A *mouse = NULL;
    DIMOUSESTATE mouse_state;
    unsigned char keys[256];
    HRESULT hr;
    int v;

    mod = GetModuleHandleW(L"dinput8.dll");
    if (mod == NULL) {
        printf("FAIL: dinput8.dll no esta cargada\n");
        return 1;
    }

    version = (PFN_TouhouShimVersion)(void *)GetProcAddress(
        mod, "TouhouShimVersion");
    if (version == NULL) {
        printf("FAIL: TouhouShimVersion ausente (se cargo la DLL de Wine)\n");
        return 1;
    }
    v = version();
    printf("TouhouShimVersion=%d\n", v);
    if (v != 1) {
        printf("FAIL: TouhouShimVersion != 1\n");
        return 1;
    }

    hr = DirectInput8Create(self, DIRECTINPUT_VERSION, &IID_IDirectInput8A,
                            (LPVOID *)&di, NULL);
    printf("DirectInput8Create: 0x%08lx\n", (unsigned long)hr);
    if (FAILED(hr)) {
        printf("FAIL: DirectInput8Create\n");
        return 1;
    }

    hr = di->lpVtbl->CreateDevice(di, &GUID_SysKeyboard, &kb, NULL);
    printf("CreateDevice: 0x%08lx\n", (unsigned long)hr);
    if (FAILED(hr)) {
        printf("FAIL: CreateDevice\n");
        di->lpVtbl->Release(di);
        return 1;
    }

    hr = kb->lpVtbl->SetDataFormat(kb, &c_dfDIKeyboard);
    printf("SetDataFormat: 0x%08lx\n", (unsigned long)hr);
    if (FAILED(hr)) {
        printf("FAIL: SetDataFormat\n");
        kb->lpVtbl->Release(kb);
        di->lpVtbl->Release(di);
        return 1;
    }

    hr = kb->lpVtbl->SetCooperativeLevel(kb, NULL,
                                         DISCL_BACKGROUND | DISCL_NONEXCLUSIVE);
    printf("SetCooperativeLevel: 0x%08lx (informativo)\n",
           (unsigned long)hr);

    hr = kb->lpVtbl->Acquire(kb);
    printf("Acquire: 0x%08lx (informativo)\n", (unsigned long)hr);

    memset(keys, 0, sizeof(keys));
    hr = kb->lpVtbl->GetDeviceState(kb, sizeof(keys), keys);
    printf("GetDeviceState: 0x%08lx (informativo)\n", (unsigned long)hr);

    kb->lpVtbl->Unacquire(kb);
    kb->lpVtbl->Release(kb);

    /* Prueba de NO-teclado: el raton debe seguir funcionando y no debe pasar
     * por la traduccion de teclado. Si no esta disponible, es informativo. */
    hr = di->lpVtbl->CreateDevice(di, &GUID_SysMouse, &mouse, NULL);
    printf("Mouse CreateDevice: 0x%08lx (informativo)\n", (unsigned long)hr);
    if (SUCCEEDED(hr) && mouse != NULL) {
        hr = mouse->lpVtbl->SetDataFormat(mouse, &c_dfDIMouse);
        printf("Mouse SetDataFormat: 0x%08lx (informativo)\n",
               (unsigned long)hr);

        hr = mouse->lpVtbl->SetCooperativeLevel(
            mouse, NULL, DISCL_BACKGROUND | DISCL_NONEXCLUSIVE);
        printf("Mouse SetCooperativeLevel: 0x%08lx (informativo)\n",
               (unsigned long)hr);

        hr = mouse->lpVtbl->Acquire(mouse);
        printf("Mouse Acquire: 0x%08lx (informativo)\n", (unsigned long)hr);

        memset(&mouse_state, 0, sizeof(mouse_state));
        hr = mouse->lpVtbl->GetDeviceState(mouse, sizeof(mouse_state),
                                           &mouse_state);
        printf("Mouse GetDeviceState(DIMOUSESTATE): 0x%08lx (informativo)\n",
               (unsigned long)hr);

        mouse->lpVtbl->Unacquire(mouse);
        mouse->lpVtbl->Release(mouse);
    }

    di->lpVtbl->Release(di);

    printf("OK\n");
    return 0;
}
