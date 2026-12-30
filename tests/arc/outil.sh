#!/bin/bash
# Le format .arc et l'outil : fichier modifie, signature absente, auteur inconnu, permissions, mise a jour coupee, desinstallation.
# A lancer en root sur Teraoctet, ou dans un Debian qui porte son nom. Tout se passe dans /tmp/essai-arc. Aucune vraie cle : elles sont creees ici.
T=/tmp/essai-arc; rm -rf $T; mkdir -p $T/maison/.config; cd $T || exit 1
export HOME=$T/maison LANG=C.UTF-8; unset XDG_DATA_HOME
A=$HOME/.local/share/teraoctet-arc/applis; AUTEURS=/usr/share/teraoctet/arc/auteurs.toml
cp $AUTEURS auteurs.avant; trap 'cp $T/auteurs.avant $AUTEURS' EXIT
bons=0; rates=0
juge() { if [ "$1" = 0 ]; then bons=$((bons+1)); echo "bon   $titre"; else rates=$((rates+1)); echo "RATE  $titre"; sed 's/^/        /' dit; fi; }
# oui « titre » « mot attendu » commande : elle doit reussir et le dire. non : elle doit refuser et dire pourquoi.
oui() { titre=$1 mot=$2; shift 2; "$@" > dit 2>&1 && grep -q -- "$mot" dit; juge $?; }
non() { titre=$1 mot=$2; shift 2; ! "$@" > dit 2>&1 && grep -q -- "$mot" dit; juge $?; }
rep() { r=$1; shift; printf "$r" | "$@"; }  # les reponses aux questions, puis la commande

icone() { python3 -c "
import struct,zlib,sys
m=lambda t,d: struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d))
c=int(sys.argv[2]); l=int(sys.argv[3])
open(sys.argv[1],'wb').write(b'\x89PNG\r\n\x1a\n'+m(b'IHDR',struct.pack('>IIBBBBB',c,l,8,2,0,0,0))+m(b'IDAT',zlib.compress((b'\0'+b'\x7a\x5c\xff'*c)*l))+m(b'IEND',b''))" "$@"; }
appli() { # dossier identifiant version permissions
    mkdir -p $1/contenu/images; icone $1/icone.png 256 256; echo "$3" > $1/contenu/images/version.txt
    printf 'nom = "Essai"\nidentifiant = "%s"\nversion = "%s"\nteraoctet-minimum = "4.3"\nprogramme = "essai"\nresume = "Une appli pour les tests"\npermissions = [%s]\n' "$2" "$3" "$4" > $1/fiche.toml
    printf '#!/bin/sh\necho bonjour\n' > $1/contenu/essai; chmod +x $1/contenu/essai
}
fait() { arc cree $1 $1.arc > dit 2>&1 && rep "$MOT\n" arc signe $1.arc cle-${2:-a}/cle-secrete.txt >> dit 2>&1 || { titre="fabrique $1"; juge 1; }; }
rien() { titre=$1; ! ls -A $A 2>/dev/null | grep . > dit; juge $?; }

MOT="quatre mots au hasard"
non "mot de passe trop court" "trop court" rep "abc\nabc\n" arc cle cle-a
non "deux mots de passe differents" "différents" rep "$MOT\nautre chose ici\n" arc cle cle-a
oui "cle creee" "C'est fait" rep "$MOT\n$MOT\n" arc cle cle-a
oui "deuxieme cle" "C'est fait" rep "$MOT\n$MOT\n" arc cle cle-b
non "une cle n'est jamais ecrasee" "déjà une clé" rep "$MOT\n$MOT\n" arc cle cle-a
oui "la cle secrete est illisible pour les autres" "^600$" stat -c %a cle-a/cle-secrete.txt

appli un fr.exemple.Essai 1.0 ''
oui "fabriquer" "Pas encore signée" arc cree un un.arc; cp un.arc sans.arc
oui "le meme dossier donne le meme fichier" "pareil" sh -c "arc cree un bis.arc && cmp bis.arc sans.arc && echo pareil"
non "mauvais mot de passe" "Mauvais mot de passe" rep "pas le bon du tout\n" arc signe un.arc cle-a/cle-secrete.txt
oui "signer" "est signée" rep "$MOT\n" arc signe un.arc cle-a/cle-secrete.txt
oui "verifier" "Signature : bonne" arc verifie un.arc
oui "la fiche est montree" "fr.exemple.Essai" arc verifie un.arc

# La meme signature, jugee par minisign, l'outil officiel.
if command -v minisign > /dev/null; then
    python3 -c "
t=open('un.arc','rb').read(); i=t.index(b'\n\n'); l=t[:i].split(b'\n'); open('corps','wb').write(t[i+2:]); open('corps.minisig','wb').write(b'\n'.join(l[2:])+b'\n'); open('corps.cle','wb').write(l[1])"
    oui "minisign officiel est d'accord" "verified" minisign -V -P "$(cat corps.cle)" -m corps
fi

# 1. Signature absente ou fichier modifie : refuse, sans question ni passe-droit.
non "signature absente" "pas signée" rep "o\no\no\n" arc installe sans.arc
python3 - <<'P'
import random
t=open('un.arc','rb').read(); i=t.index(b'\n\n')
random.seed(4); places=[0,20,40,i-90,i-3,i,i+2,i+3,len(t)-1]+[random.randrange(i+2,len(t)) for _ in range(31)]
for n,p in enumerate(places): open(f'mod-{n:02d}.arc','wb').write(t[:p]+bytes([t[p]^1])+t[p+1:])
open('mod-coupe.arc','wb').write(t[:-10]); open('mod-long.arc','wb').write(t+b'x'); open('mod-double.arc','wb').write(t+t[i+2:])
s=open('sans.arc','rb').read(); l=t[:i].split(b'\n')
open('mod-sans-cle.arc','wb').write(l[0]+b'\n'+b'\n'.join(l[2:])+b'\n\n'+t[i+2:]); open('mod-zip.arc','wb').write(b'PK\x03\x04'+t); open('mod-vide.arc','wb').write(b'')
P
passe=0; for f in mod-*.arc; do rep "o\no\no\n" arc installe $f > dit 2>&1 && { passe=1; echo "$f accepte" >> dit; break; }; done
titre="$(ls mod-*.arc | wc -l) fichiers modifies, tous refuses"; juge $passe
non "un fichier modifie le dit" "modifié ou abîmé" arc verifie mod-20.arc
non "la Boutique refuse le fichier modifie" "modifié ou abîmé" arc examine mod-20.arc
non "la Boutique refuse l'appli sans signature" "pas signée" arc examine sans.arc
oui "la Boutique lit la fiche" 'identifiant = "fr.exemple.Essai"' arc examine un.arc
appli autre fr.exemple.Essai 6.6 ''; fait autre b
sceau() { arc examine $1 | sed -n 's/^sceau = "\(.*\)"/\1/p'; }
non "le fichier a change pendant qu'on lisait la fenetre" "a changé" arc installe un.arc --accord "$(sceau autre.arc)"
python3 -c "
a=open('un.arc','rb').read(); b=open('autre.arc','rb').read(); i=a.index(b'\n\n'); j=b.index(b'\n\n'); open('echange.arc','wb').write(a[:i]+b[j:])"
non "la signature d'une autre appli" "modifié ou abîmé" rep "o\n" arc installe echange.arc
rien "apres tous ces refus, rien n'est installe"

# 2. L'auteur.
non "auteur inconnu : signale, et non par defaut" "auteur inconnu" rep "\n" arc installe un.arc
rien "non veut dire non"
oui "auteur inconnu accepte" "est installée" rep "o\n" arc installe un.arc
oui "la liste" "fr.exemple.Essai	1.0" arc liste
oui "l'icone du panneau" "Exec=/usr/bin/arc ouvre fr.exemple.Essai" cat $HOME/.local/share/applications/fr.exemple.Essai.desktop
non "mise a jour signee par un autre" "pas signée par l'auteur" rep "o\n" arc installe autre.arc
oui "l'ancienne est toujours la" "1.0" cat $A/fr.exemple.Essai/contenu/images/version.txt
appli faux org.teraoctet.Horloge 1.0 ''; fait faux b
non "un inconnu se fait passer pour Teraoctet" "se fait passer" rep "o\n" arc installe faux.arc
printf '[[auteur]]\nnom = "Studio Essai"\ncle = "%s"\n' "$(cat cle-b/cle-publique.txt)" > $AUTEURS
non "un auteur connu non plus" "se fait passer" rep "o\n" arc installe faux.arc
appli connu fr.studio.Dessin 1.0 '"alarmes", "carte-graphique"'; fait connu b
oui "auteur connu : aucune question sur lui" "Studio Essai (vérifié)" rep "n\nn\n" arc installe connu.arc
echo 'bloque = true' >> $AUTEURS
non "cle volee, bloquee" "bloquée" rep "o\n" arc installe connu.arc
arc desinstalle fr.studio.Dessin > dit 2>&1
sed -i 's/Studio Essai/Teraoctet/; /bloque = true/d' $AUTEURS
oui "la cle de Teraoctet, elle, peut" "Teraoctet (vérifié)" rep "" arc installe faux.arc
arc desinstalle org.teraoctet.Horloge > dit 2>&1; cp auteurs.avant $AUTEURS
# Une appli livree avec le systeme : elle est dans la liste de la Boutique, et ne se desinstalle pas.
S=/usr/share/teraoctet/arc/applis/fr.exemple.Systeme; appli syst fr.exemple.Systeme 1.0 '"alarmes"'; mkdir -p $S; cp -r syst/. $S/
printf 'cle = ""\ndemandees = ["alarmes"]\naccordees = ["alarmes"]\n' > $S/installee.toml
oui "une appli du systeme est connue" "systeme = true" arc installees
non "elle ne se desinstalle pas" "fait partie de Teraoctet" arc desinstalle fr.exemple.Systeme
rm -r $S

# 3. La fiche.
mauvaise() { titre="$1"; rm -rf m; cp -r un m; sed -i "$2" m/fiche.toml; non "$1" "$3" arc cree m m.arc; }
mauvaise "permission inventee" 's/permissions = .*/permissions = ["tout"]/' "n'existe pas"
mauvaise "permission en double" 's/permissions = .*/permissions = ["images", "images:lecture"]/' "deux fois"
mauvaise "identifiant avec un chemin" 's#fr.exemple.Essai#../../etc.a.b#' "identifiant"
mauvaise "programme hors du dossier" 's#programme = .*#programme = "../../bin/sh"#' "programme"
mauvaise "nom sur deux lignes" 's#nom = .*#nom = "Essai\\nExec=sh"#' "Le nom"
mauvaise "nom ecrit a l'envers" 's#nom = .*#nom = "Essai\\u202Efdp"#' "Le nom"
mauvaise "ligne inconnue" 's#^nom#surprise = 1\nnom#' "fiche"
rm -rf m; cp -r un m; icone m/icone.png 256 100; non "icone pas carree" "carrée" arc cree m m.arc
appli futur fr.exemple.Futur 1.0 '"teleportation"'; sed -i 's/"4.3"/"99.0"/; s/"teleportation"//' futur/fiche.toml; fait futur
non "demande un Teraoctet plus recent" "99.0 ou plus récent" rep "o\n" arc installe futur.arc
echo '[Desktop Entry]' > /usr/share/applications/fr.exemple.Prise.desktop; appli prise fr.exemple.Prise 1.0 ''; fait prise
non "nom deja pris par une autre appli" "déjà" rep "o\n" arc installe prise.arc; rm /usr/share/applications/fr.exemple.Prise.desktop

# 4. Des archives piegees, bien signees par un inconnu.
piege() { python3 - "$1" <<'P'
import io,sys,tarfile
q=sys.argv[1]; t=tarfile.open('piege.tar','w',format=tarfile.GNU_FORMAT)
def f(n,d,**k):
    i=tarfile.TarInfo(n); i.size=len(d); i.mode=0o755
    for a,b in k.items(): setattr(i,a,b)
    t.addfile(i,io.BytesIO(d) if i.isfile() else None)
f('fiche.toml',open('un/fiche.toml','rb').read().replace(b'Essai"\nversion',b'Piege"\nversion')); f('icone.png',open('un/icone.png','rb').read())
f('contenu/essai',b'#!/bin/sh\n')
if q=='raccourci': f('contenu/images',b'',type=tarfile.SYMTYPE,linkname='/tmp/essai-arc/maison'); f('contenu/images/pirate',b'x')
if q=='lien': f('contenu/lien',b'',type=tarfile.LNKTYPE,linkname='/etc/passwd')
if q=='remonte': f('contenu/../../../../../../pirate',b'x')
if q=='absolu': f('/tmp/essai-arc/maison/pirate',b'x')
if q=='disque': f('contenu/disque',b'',type=tarfile.BLKTYPE,devmajor=8,devminor=0)
if q=='note': f('installee.toml',b'cle = ""\ndemandees = []\naccordees = ["micro"]\n')
if q=='double': f('contenu/essai',b'autre')
t.close()
P
    zstd -q -f piege.tar -o piege.zst; { printf 'TERAOCTET-ARC 1\n-\n\n'; cat piege.zst; } > piege-$1.arc; rep "$MOT\n" arc signe piege-$1.arc cle-b/cle-secrete.txt > /dev/null
    non "archive piegee : $1" "$2" rep "o\no\n" arc installe piege-$1.arc; }
for q in raccourci lien remonte absolu disque note; do piege $q "interdit"; done; piege double "exist"
titre="aucun fichier n'est sorti du dossier"; find / -name 'pirate*' -not -path '/proc/*' -not -path '*/WhiteSur-cursors/*' 2>/dev/null > dit; [ ! -s dit ] && [ ! -e $A/fr.exemple.Piege ]; juge $?

# 5. Les permissions et les mises a jour.
appli p1 fr.exemple.Droits 1.0 '"internet", "micro"'; fait p1; appli p2 fr.exemple.Droits 1.10 '"internet", "micro", "images:lecture"'; fait p2; appli p3 fr.exemple.Droits 1.9 ''; fait p3
oui "accord donne dans la Boutique" "est installée" arc installe p1.arc --accord "$(sceau p1.arc)" micro camera
oui "seulement ce qui est accepte, et demande par l'appli" "micro$" arc liste
oui "la Boutique relit les reponses" "accordee = true" arc installees
oui "changer d'avis avec le meme fichier" "est installée" arc installe p1.arc --accord "$(sceau p1.arc)"
oui "tout refuse" "Essai	$" arc liste
arc desinstalle fr.exemple.Droits > dit 2>&1
oui "une seule permission acceptee sur deux" "est installée" rep "o\no\nn\n" arc installe p1.arc
oui "seule celle-la est accordee" "internet$" arc liste
oui "la mise a jour ne demande que la nouvelle" "1.0 → 1.10" rep "o\n" arc met-a-jour p2.arc
oui "le refus d'avant reste un refus" "internet,images:lecture$" arc liste
non "version plus ancienne" "plus ancienne" rep "o\n" arc installe p3.arc
non "mettre a jour ce qui n'est pas installe" "pas installée" arc met-a-jour prise.arc
if [ -e /usr/bin/bwrap ]; then
    python3 -c "
import fcntl,time
f=open('$HOME/.local/share/teraoctet-arc/verrous/fr.exemple.Droits'); fcntl.lockf(f,fcntl.LOCK_SH); time.sleep(3)" & sleep .7
    non "mise a jour pendant qu'elle est ouverte" "Ferme-la" arc met-a-jour p2.arc; non "desinstallation pendant qu'elle est ouverte" "Ferme-la" arc desinstalle fr.exemple.Droits; wait
fi

# 6. Une mise a jour coupee en plein milieu, a des moments differents.
for v in 1.0 2.0; do
    appli g$v fr.exemple.Grosse $v ''; mkdir g$v/contenu/donnees
    for i in $(seq 150); do head -c 200000 /dev/urandom > g$v/contenu/donnees/$i; done
    (cd g$v/contenu && find . -type f ! -name empreintes | sort | xargs sha256sum > empreintes); fait g$v
done
entiere() { (cd $A/fr.exemple.Grosse/contenu && sha256sum -c --quiet empreintes) && [ "$(sed -n 's/^version = //p' $A/fr.exemple.Grosse/fiche.toml)" = "\"$(cat $A/fr.exemple.Grosse/contenu/images/version.txt)\"" ]; }
rep "o\n" arc installe g1.0.arc > dit 2>&1; d=$(date +%s%N); arc met-a-jour g2.0.arc > dit 2>&1; d=$(( ($(date +%s%N) - d) / 1000000 )); echo "      une mise a jour de 30 Mo dure $d ms"
casse=0 restee=0 passee=0 brouillons=0
for i in $(seq 0 29); do
    arc desinstalle fr.exemple.Grosse > /dev/null; rep "o\n" arc installe g1.0.arc > /dev/null || casse=1
    arc met-a-jour g2.0.arc > /dev/null 2>&1 & p=$!; sleep $(awk "BEGIN { print $d * $i / 29000 }"); kill -9 $p 2>/dev/null; wait $p 2>/dev/null
    [ -e $A/.neuf ] && brouillons=$((brouillons+1))
    entiere > dit 2>&1 || { casse=1; break; }
    case "$(arc liste)" in *Grosse*1.0*) restee=$((restee+1));; *Grosse*2.0*) passee=$((passee+1));; *) casse=1; arc liste > dit; break;; esac
done
titre="30 coupures : $restee fois l'ancienne version, $passee fois la nouvelle, toujours entiere ($brouillons brouillons laisses)"; juge $casse
oui "la mise a jour repart ensuite" "2.0 est installée" arc met-a-jour g2.0.arc
titre="plus de brouillon"; ls -A $A > dit; ! grep -q neuf dit; juge $?
if mkdir petit && mount -t tmpfs -o size=80m x petit 2>/dev/null; then
    export XDG_DATA_HOME=$T/petit; A=$T/petit/teraoctet-arc/applis; rep "o\n" arc installe g1.0.arc > /dev/null
    non "plus de place sur le disque" "space" arc met-a-jour g2.0.arc
    titre="l'ancienne version est entiere"; entiere > dit 2>&1; juge $?; titre="la place est rendue"; ls -A $A > dit; ! grep -q neuf dit; juge $?
    unset XDG_DATA_HOME; umount petit; A=$HOME/.local/share/teraoctet-arc/applis
fi

# 7. Desinstaller.
mkdir -p $HOME/.local/share/teraoctet-arc/donnees/fr.exemple.Droits; echo "mes reglages" > $HOME/.local/share/teraoctet-arc/donnees/fr.exemple.Droits/reglages.txt
oui "desinstaller" "dans la corbeille" arc desinstalle fr.exemple.Droits
oui "les reglages sont recuperables" "mes reglages" cat $HOME/.local/share/Trash/files/fr.exemple.Droits/reglages.txt
rm -rf $HOME/.local/share/Trash
for i in Essai Grosse; do oui "desinstaller $i" "désinstallée" arc desinstalle fr.exemple.$i; done
titre="il ne reste rien"; { find $HOME -name '*exemple*'; grep -rl exemple $HOME; } > dit; [ ! -s dit ]; juge $?
non "desinstaller ce qui n'existe pas" "pas installée" arc desinstalle fr.exemple.Rien
non "desinstaller un chemin" "pas installée" arc desinstalle ../../../.config
echo "BILAN : $bons bons, $rates rates"
[ $rates = 0 ]
