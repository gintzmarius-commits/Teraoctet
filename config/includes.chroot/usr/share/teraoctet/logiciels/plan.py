#!/usr/bin/env python3
"""Donne a Logiciels une barre laterale : lit gs-shell.ui sur l'entree, ecrit le nouveau plan sur la sortie.

Tous les elements que le programme cherche par leur nom sont gardes ; on ne fait que les deplacer.
"""
import sys
import xml.etree.ElementTree as ET

arbre = ET.parse(sys.stdin)
racine = arbre.getroot()
parent = {enfant: p for p in racine.iter() for enfant in p}
ids = {o.get("id"): o for o in racine.iter("object") if o.get("id")}


def remonter(noeud, test):
    while not test(noeud):
        noeud = parent[noeud]
    return noeud


def lire(texte):
    return ET.fromstring(texte)


entete = ids["main_header"]
vue = remonter(entete, lambda n: n.get("class") == "AdwToolbarView")
place = parent[vue]

# Champ de recherche : dans la barre laterale, toujours visible. La loupe et sa barre restent, cachees.
recherche = ids["entry_search"]
parent[recherche].remove(recherche)
barre = remonter(ids["search_bar"], lambda n: n.tag == "child")
vue.remove(barre)
barre.attrib.pop("type", None)
loupe = remonter(ids["search_button"], lambda n: n.tag == "child")
entete.remove(loupe)
loupe.attrib.pop("type", None)

entete.remove(next(p for p in entete.findall("property") if p.get("name") == "title-widget"))
entete.append(lire('<property name="show-title">False</property>'))
for reglage in racine.iter("setter"):
    if reglage.get("object") == "main_header":
        reglage.set("object", "partage")
        reglage.set("property", "show-sidebar")
        reglage.text = "False"

# "Rechercher" devient une page comme les autres, juste apres "Explorer".
pages = ids["stack_main"]
page = remonter(ids["search_page"], lambda n: n.tag == "child")
page[0].append(lire('<property name="title" translatable="yes">Search</property>'))
page[0].append(lire('<property name="icon-name">edit-find-symbolic</property>'))
pages.remove(page)
pages.insert(list(pages).index(remonter(ids["overview_page"], lambda n: n.tag == "child" and parent[n] is pages)) + 1, page)

# Les autres pages (fiche d'une application, categories) n'ont pas de barre laterale : fond presque plein.
for autre in list(racine.iter('object')):
    if autre.get('class') == 'AdwToolbarView' and autre is not vue:
        autre.append(lire('<style><class name="plein"/></style>'))

recherche.find("property[@name='placeholder_text']").text = 'Search'

LIGNE = """<?xml version="1.0" encoding="UTF-8"?>
<interface><template class="GtkListItem"><property name="child"><object class="GtkBox">
<binding name="visible"><lookup name="visible" type="AdwViewStackPage"><lookup name="item">GtkListItem</lookup></lookup></binding>
<child><object class="GtkImage"><binding name="icon-name"><lookup name="icon-name" type="AdwViewStackPage"><lookup name="item">GtkListItem</lookup></lookup></binding></object></child>
<child><object class="GtkLabel"><property name="use-underline">True</property><property name="xalign">0</property><property name="hexpand">True</property>
<binding name="label"><lookup name="title" type="AdwViewStackPage"><lookup name="item">GtkListItem</lookup></lookup></binding></object></child>
<child><object class="GtkLabel"><style><class name="badge"/></style>
<binding name="label"><lookup name="badge-number" type="AdwViewStackPage"><lookup name="item">GtkListItem</lookup></lookup></binding>
<binding name="visible"><lookup name="badge-number" type="AdwViewStackPage"><lookup name="item">GtkListItem</lookup></lookup></binding></object></child>
</object></property></template></interface>"""

partage = lire("""
<object class="AdwOverlaySplitView" id="partage">
  <property name="min-sidebar-width">240</property>
  <property name="max-sidebar-width">240</property>
  <property name="sidebar">
    <object class="AdwToolbarView">
      <child type="top"><object class="AdwHeaderBar"><property name="show-title">False</property></object></child>
      <property name="content">
        <object class="GtkBox">
          <property name="orientation">vertical</property>
          <property name="spacing">10</property>
          <property name="margin-start">10</property>
          <property name="margin-end">10</property>
          <child><object class="GtkListView">
            <property name="model" bind-source="stack_main" bind-property="pages" bind-flags="sync-create"/>
            <property name="vexpand">True</property>
            <property name="factory"><object class="GtkBuilderListItemFactory"><property name="bytes"/></object></property>
            <style><class name="navigation-sidebar"/><class name="magasin"/></style>
          </object></child>
          <child><object class="GtkBox"><property name="visible">False</property></object></child>
        </object>
      </property>
    </object>
  </property>
  <property name="content"/>
</object>""")
boite = partage.find(".//object[@class='GtkBox']")
boite.find(".//property[@name='bytes']").text = LIGNE
champ = ET.Element("child")
champ.append(recherche)
boite.insert(4, champ)
cachee = boite.findall("child")[-1][0]
cachee.append(loupe)
cachee.append(barre)
place.remove(vue)
partage.findall("property")[-1].append(vue)
place.append(partage)

nouveaux = {o.get("id") for o in racine.iter("object") if o.get("id")}
assert nouveaux == set(ids) | {"partage"}, set(ids) ^ nouveaux
sys.stdout.write(ET.tostring(racine, encoding="unicode"))
