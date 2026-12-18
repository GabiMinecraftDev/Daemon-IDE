# Daemon IDE

Daemon IDE est un éditeur de code léger et natif écrit en Rust. Il utilise
[egui](https://github.com/emilk/egui) avec le renderer Glow et propose une
interface sombre composée d’un explorateur de fichiers, d’un éditeur à onglets
et d’un terminal intégré.

## Fonctionnalités

- Interface native légère avec rendu GPU
- Explorateur de dossiers, fichiers cachés inclus sur demande
- Création, renommage, suppression, copie, coupe et collage de fichiers
- Ouverture d’un dossier comme espace de travail
- Éditeur à onglets avec détection de modification
- Ouverture, création, sauvegarde et sauvegarde sous
- Coloration syntaxique
- Complétion de code
- Terminal système intégré
- Menus Fichier, Édition, Sélection, Affichage, Terminal et Aide
- Prise en charge des raccourcis classiques

### Raccourcis

| Action | Raccourci |
| --- | --- |
| Nouveau fichier | `Ctrl+N` |
| Ouvrir un fichier | `Ctrl+O` |
| Sauvegarder | `Ctrl+S` |
| Fermer l’onglet | `Ctrl+W` |
| Tout sélectionner | `Ctrl+A` |
| Afficher ou masquer le terminal | <kbd>Ctrl</kbd>+<kbd>`</kbd> |

> Sur macOS, les touches de modification peuvent être adaptées par le système
> et egui.

## Prérequis

- Rust et Cargo
- Un système graphique compatible OpenGL
- Un toolchain de compilation Rust pour la plateforme ciblée

Les scripts de compilation inclus permettent également de produire des binaires
croisés depuis Linux ou Windows. La compilation croisée peut nécessiter les
outils et bibliothèques supplémentaires propres à la cible.

## Compilation locale

Depuis la racine du projet :

```sh
cargo build --release
```

Le binaire est produit dans `target/release/daemonide` sur Linux/macOS ou
`target/release/daemonide.exe` sur Windows.

Pour lancer Daemon IDE directement :

```sh
cargo run --release
```

## Compilation et installation

Les scripts sont organisés par système hôte dans le dossier `builds/`.

### Linux

Compilation locale :

```sh
./builds/Linux/build-linux.sh
```

Installation locale dans `~/.local/opt/daemonide` :

```sh
./builds/Linux/install.sh
```

Le script d’installation ajoute une entrée d’application dans
`~/.local/share/applications/` et l’icône dans
`~/.local/share/icons/hicolor/256x256/apps/`.

### macOS

Compilation pour Apple Silicon :

```sh
./builds/MacOS/build-mac.sh
```

Installation locale dans `~/Applications/Daemon IDE.app` :

```sh
./builds/MacOS/install.sh
```

### Windows

Depuis l’invite de commandes ou PowerShell, à la racine du projet :

```bat
builds\Windows\build-win.bat
```

Puis, dans PowerShell :

```powershell
.\builds\Windows\install.ps1
```

La compilation utilise la cible `x86_64-pc-windows-gnu` et le script
d’installation attend le fichier
`target\x86_64-pc-windows-gnu\release\daemonide.exe`.

L’application est installée dans
`%LOCALAPPDATA%\Programs\DaemonIDE` et un raccourci est ajouté au menu Démarrer.
Sous Windows, Daemon IDE détecte les GPU dédiés NVIDIA, AMD et Intel Arc et
enregistre dans les préférences graphiques Windows le GPU à privilégier selon
la source d’alimentation. Ce choix est pris en compte au prochain lancement.

## Compilation croisée

Des scripts de compilation sont également présents pour chaque combinaison
hôte/cible prise en charge par le projet :

```text
builds/Linux/     scripts Linux
builds/MacOS/     scripts macOS
builds/Windows/   scripts Windows
```

Examinez le script correspondant à la plateforme d’origine avant une compilation
croisée : le compilateur, les bibliothèques système et les target triples Rust
doivent être installés pour la cible visée.

## Structure du projet

```text
src/
├── main.rs                 Point d’entrée de l’application
├── eframe_app/             Fenêtre native, événements et boucle eframe
├── egui_ui/                Interface, éditeur, explorateur et terminal
├── file_manager.rs         Gestion des fichiers
└── gpu_renderer.rs         Gestion et détection du GPU

plutonium-engine/           Moteur d’édition et coloration
builds/                     Scripts de compilation et d’installation
icons/                      Icônes de l’application
```

## Stack technique

- Rust 2021
- egui / eframe
- Glow / OpenGL
- Syntect pour la coloration syntaxique
- Ropey pour les tampons texte
- portable-pty pour le terminal intégré
- rfd pour les boîtes de dialogue système
