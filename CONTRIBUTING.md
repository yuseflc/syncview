# Trabajar en SyncView

Al clonar el repositorio, activa los hooks que comprueban estas reglas. Git no lo hace solo:

```powershell
git config core.hooksPath .githooks
```

No los saltes con `--no-verify`. Cómo compilar y probar la app está en el [README](README.md).

## Ramas

| Rama | Qué es |
| --- | --- |
| `main` | Lo publicado. El servidor de Render sale de aquí |
| `staging` | La próxima versión. Todo entra primero aquí |
| `dev-<usuario>` | El trabajo de cada persona, con su usuario de GitHub |

`staging` y `main` tienen un **historial lineal**, sin commits de merge. El trabajo se pone encima de `staging` con un rebase, nunca con `git merge` ni con un `git pull` a secas. Nadie reescribe ni borra `staging` o `main`.

## Commits

```text
[Tipo] Asunto en infinitivo

Por qué hacía falta, si el asunto no lo deja claro.
```

- En español. El asunto empieza con mayúscula, no lleva punto final y ocupa 72 caracteres como mucho, tipo incluido.
- Un commit es un solo cambio lógico. Si el asunto necesita una «y», quizá sean dos.
- Sin atribución de IA: ni `Co-Authored-By` de un asistente ni «Generated with…». Quien hace el commit responde del código.

| Tipo | Para |
| --- | --- |
| `[Feature]` | Algo nuevo que se puede hacer |
| `[Fix]` | Un fallo |
| `[HotFix]` | Un fallo grave de la versión publicada, que no puede esperar |
| `[Backend]` | Lo que funciona por detrás: servidor, sincronización, red, envío de archivos |
| `[Design]` | El aspecto: interfaz, reproductor, iconos, textos |
| `[Refactor]` | Código que cambia sin cambiar lo que hace |
| `[Perf]` | Menos memoria, procesador o tráfico |
| `[Docs]` | Documentación |
| `[Test]` | Pruebas |
| `[Build]` | Dependencias, compilación, instalador y `Dockerfile` |
| `[CI]` | Comprobaciones automáticas en GitHub |
| `[Chore]` | Mantenimiento que no encaja en otro tipo |
| `[Revert]` | Deshacer un commit. El cuerpo dice cuál y por qué |
| `[Release]` | Un número de versión nuevo |

Si encajan dos, manda lo que hace el commit y no dónde lo hace: un fallo del servidor es `[Fix]`.

## Subir un cambio

1. Pon tu trabajo encima de lo último:

   ```powershell
   git fetch origin
   git rebase origin/staging
   ```

2. Pasa las comprobaciones de la sección «Código» del README. Tienen que ir bien todas.

3. Sube tu rama y avanza `staging`:

   ```powershell
   git push --force-with-lease origin dev-<usuario>
   git push origin dev-<usuario>:staging
   ```

   Si el segundo se rechaza, alguien ha subido algo antes: vuelve al paso 1. Forzar solo vale en tu propia rama.

## Publicar

Cuando lo que hay en `staging` está listo, `main` avanza hasta ahí, también sin merge:

```powershell
git fetch origin
git push origin origin/staging:refs/heads/main
```

El servidor no se actualiza solo: hay que desplegarlo a mano en Render, y eso cierra las salas abiertas.
