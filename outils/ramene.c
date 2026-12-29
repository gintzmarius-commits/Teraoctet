/* Ramene a l'ecran les fenetres d'installeur que Wine a rangees dehors.

   GNOME annonce toute fenetre neuve de Wine comme reduite pendant un instant. Si un installeur .msi passe a sa page
   suivante juste a ce moment, Wine place cette page en 32767 : elle existe, mais personne ne la voit.
   Tourne a cote de l'installeur, et s'arrete des que son propre fichier est efface. */
#include <windows.h>

static BOOL CALLBACK voit(HWND f, LPARAM ou)
{
    RECT r, *z = (RECT *)ou;

    if (IsWindowVisible(f) && !IsIconic(f) && GetWindowRect(f, &r) && r.left > 16000 && r.right > r.left)
        SetWindowPos(f, 0, (z->left + z->right - r.right + r.left) / 2, (z->top + z->bottom - r.bottom + r.top) / 2, 0, 0, SWP_NOSIZE | SWP_NOZORDER);
    return TRUE;
}

int WINAPI WinMain(HINSTANCE i, HINSTANCE avant, LPSTR mots, int montre)
{
    WCHAR moi[MAX_PATH];
    RECT zone;

    GetModuleFileNameW(0, moi, MAX_PATH);
    while (GetFileAttributesW(moi) != INVALID_FILE_ATTRIBUTES) {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &zone, 0);
        EnumWindows(voit, (LPARAM)&zone);
        Sleep(200);
    }
    return 0;
}
