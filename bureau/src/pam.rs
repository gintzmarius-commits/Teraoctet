//! Demande à Debian si c'est le bon mot de passe. Rien n'est vérifié par nous : PAM s'en charge, avec les règles de /etc/pam.d/teraoctet-verrou.
use std::{
    ffi::{c_char, c_int, c_void, CStr, CString},
    ptr::{null, null_mut},
};

const SUCCES: c_int = 0;
const REFUS: c_int = 7; // PAM_AUTH_ERR
const ECHO_NON: c_int = 1; // PAM_PROMPT_ECHO_OFF
const DISCUTE_MAL: c_int = 19; // PAM_CONV_ERR

#[repr(C)]
struct Message {
    genre: c_int,
    texte: *const c_char,
}

#[repr(C)]
struct Reponse {
    texte: *mut c_char,
    code: c_int,
}

#[repr(C)]
struct Discussion {
    f: unsafe extern "C" fn(c_int, *mut *const Message, *mut *mut Reponse, *mut c_void) -> c_int,
    a_nous: *mut c_void,
}

#[link(name = "pam")]
extern "C" {
    fn pam_start(service: *const c_char, compte: *const c_char, d: *const Discussion, h: *mut *mut c_void) -> c_int;
    fn pam_authenticate(h: *mut c_void, options: c_int) -> c_int;
    fn pam_strerror(h: *mut c_void, code: c_int) -> *const c_char;
    fn pam_end(h: *mut c_void, code: c_int) -> c_int;
}

/// PAM pose ses questions ; on répond le mot de passe à celle qui le cache, et rien aux autres.
unsafe extern "C" fn repond(n: c_int, questions: *mut *const Message, reponses: *mut *mut Reponse, mots: *mut c_void) -> c_int {
    let n = n.max(0) as usize;
    // PAM libère lui-même les réponses, avec free().
    let r = libc::calloc(n.max(1), std::mem::size_of::<Reponse>()).cast::<Reponse>();
    if r.is_null() {
        return DISCUTE_MAL;
    }
    for i in 0..n {
        if (**questions.add(i)).genre == ECHO_NON {
            (*r.add(i)).texte = libc::strdup(mots.cast());
        }
    }
    *reponses = r;
    SUCCES
}

/// Vrai : c'est le bon. Faux : non. Erreur : on n'a pas pu savoir. Bloque deux secondes quand c'est non.
pub fn bon(mots: String) -> Result<bool, String> {
    let mut mots = CString::new(mots).map_err(|_| "caractère impossible")?.into_bytes_with_nul();
    // SAFETY : tout ce qu'on prête à PAM vit jusqu'à pam_end, dans cette fonction.
    unsafe {
        let qui = libc::getpwuid(libc::getuid());
        if qui.is_null() {
            return Err("compte inconnu".into());
        }
        let d = Discussion { f: repond, a_nous: mots.as_mut_ptr().cast() };
        let mut h = null_mut();
        let mut code = pam_start(c"teraoctet-verrou".as_ptr(), (*qui).pw_name, &d, &mut h);
        if code == SUCCES {
            code = pam_authenticate(h, 0);
        }
        let dit = pam_strerror(h, code);
        let dit = if dit == null() { String::new() } else { CStr::from_ptr(dit).to_string_lossy().into_owned() };
        if !h.is_null() {
            pam_end(h, code);
        }
        // Le mot de passe ne reste pas dans la mémoire.
        for b in &mut mots {
            std::ptr::write_volatile(b, 0);
        }
        match code {
            SUCCES => Ok(true),
            REFUS => Ok(false),
            _ => Err(dit),
        }
    }
}
