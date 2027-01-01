# Cliclac

[English](README.en.md)

Outil de capture d'écran léger pour Windows. Il place dans le presse-papiers une image **déjà compressée** (JPG, PNG ou WebP). Collée dans PowerPoint, elle garde son format et son poids.

![Fenêtre des paramètres](docs/parametres.png)

## Pourquoi

La plupart des outils de capture copient une image PNG ou non compressée. Une présentation remplie de captures devient vite très lourde, et PowerPoint ne sait pas convertir ces images en JPG. Cliclac compresse avant de copier.

- Un seul exe d'environ 1,3 Mo, portable, sans installateur ni droits administrateur
- Aucune connexion réseau, aucune collecte de données

## Utilisation

Windows 10 ou 11, 64 bits. Télécharger la [dernière version](https://github.com/claupierr/app-cliclac/releases), copier `cliclac.exe` dans un dossier où l'on peut écrire, puis le lancer. L'icône bleue apparaît près de l'horloge, parfois derrière la flèche `^`.

| Action | Par défaut |
|---|---|
| Capturer une zone | F8 (Échap ou clic droit pour annuler) |
| Re-capturer la dernière zone | Maj+F8 |
| Enregistrer la dernière capture, Paramètres, Quitter | clic droit sur l'icône |

Un autre outil de capture (Greenshot, par exemple) peut déjà occuper F8 : le quitter ou choisir une autre touche.

L'exe n'est pas signé : Windows SmartScreen peut afficher un avertissement au premier lancement.

## Quel format choisir ?

| Contenu | Format conseillé | Exemple mesuré |
|---|---|---|
| Photo, carte, écran chargé | JPG 80 % | 102 Ko, contre 1017 Ko en PNG 24 bits |
| Texte, logiciel, tableau | PNG 8 bits | 16 Ko, contre 36 Ko en JPG 80 % |
| Web, archivage | WebP | à éviter dans PowerPoint, qui le convertit en PNG plus lourd |

## Nom des fichiers

`YYYY` année, `MM` mois, `DD` jour, `hh` heure, `nn` minutes, `ss` secondes, `extension` selon le format.
Un fichier existant n'est jamais écrasé.

## Fichiers et désinstallation

- Réglages : `cliclac.toml`, à côté de l'exe.
- Lancement au démarrage : une entrée dans `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, seulement si la case est cochée.
- Format WebP uniquement : des fichiers temporaires dans `%TEMP%\Cliclac`, supprimés à la fermeture, ou au lancement suivant si l'un d'eux est encore dans le presse-papiers.

Pour désinstaller : décocher le lancement au démarrage, quitter, supprimer le dossier.

## Limites connues

- L'interface est en français uniquement.
- Plusieurs écrans et échelles d'affichage autres que 100 % : pris en charge par le code, pas encore testés en conditions réelles.

## Compiler et contribuer

Voir [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

[MIT](LICENSE). Composants tiers : [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).
