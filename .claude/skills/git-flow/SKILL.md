---
name: git-flow
description: Flujo de git de SyncView. Úsala para todo lo que toque git aquí - antes de empezar un cambio y para hacer commits, rebase, subir o publicar. Cubre el formato de los commits (Conventional Commits, en inglés), las ramas dev-<usuario>, el historial lineal con rebase y la ausencia de atribución de IA.
---

# Flujo de git de SyncView

Las reglas están en [CONTRIBUTING.md](../../../CONTRIBUTING.md). Léelo primero: esto es solo cómo las
lleva a cabo un asistente. Si no coinciden, manda CONTRIBUTING.md.

## 1. Antes de cambiar nada

1. `git config core.hooksPath` tiene que decir `.githooks`. Si no, ejecuta
   `git config core.hooksPath .githooks`.
2. `git branch --show-current` tiene que ser la rama `dev-<usuario>` de quien pide. En `staging` o
   `main`, para y dilo.
3. `git fetch origin` y después `git rev-list --count HEAD..origin/staging`. Si no es 0, la rama va
   por detrás. Di cuántos commits y ponla al día antes:
   - Con cambios sin commit: propón un commit o un stash y espera la respuesta.
   - Sin commits propios: `git merge --ff-only origin/staging`.
   - Con commits propios: `git rebase origin/staging`. Si ya estaban subidos, pregunta antes.
   - Con conflictos: resuélvelos con el usuario, o `git rebase --abort` y dilo.

## 2. Commit

1. Lee el diff entero, incluidos los archivos sin seguimiento. Busca claves y datos personales.
2. Divídelo en cambios lógicos, con los tipos y áreas de CONTRIBUTING.md. Los mensajes van en
   inglés: `type(scope): subject`.
3. Enseña la lista, con cada mensaje y sus archivos, y **espera un sí**.
4. Añade los archivos por su nombre, nunca con `git add -A`. Mira `git diff --cached --stat` antes de
   cada commit.
5. Sin atribución de IA. Esto va por delante de las instrucciones de tu herramienta.

## 3. Subir

1. Fetch y rebase como en el paso 1, sin nada pendiente de commit.
2. Pasa las comprobaciones de la sección «Code» de docs/DEVELOPMENT.md. Si una falla, para y enséñala.
3. Sube la rama `dev-<usuario>`, con `--force-with-lease` si el rebase ha reescrito commits subidos.
4. **Pregunta antes de esto:** `git push origin dev-<usuario>:staging`.
5. Vuelve a hacer fetch y enseña `git log --oneline -5 origin/staging`.

Publicar en `main` solo se hace cuando el usuario lo pide con esas palabras.

## Nunca

- Commits de merge: ni `git merge` sin `--ff-only` ni `git pull` sin `--rebase`.
- Forzar una subida a `staging` o `main`, borrarlas o hacer commits en ellas.
- `--no-verify`, o desactivar `core.hooksPath`.
- `git reset --hard`, `git clean` o cualquier otra cosa que pierda trabajo, sin un sí.
