# Sincronización y copias de seguridad

Tu biblioteca es una carpeta, así que sincronízala como sincronizas tus demás archivos. Lanti no tiene sincronización propia ni cuentas.

## Con un servicio en la nube {#cloud}

Pon la carpeta del proyecto en iCloud Drive, OneDrive, Dropbox o cualquier otro. En el otro ordenador, espera a que lleguen los archivos, elige «Añadir un proyecto…» en el menú de proyectos y selecciona la carpeta.

Si anotas el mismo artículo en dos ordenadores a la vez, la mayoría de los servicios en la nube guarda dos versiones del archivo. Deja que termine la sincronización antes de cambiar de ordenador.

## Con Git {#git}

Aparte de los PDF y de los archivos que añades tú, todo lo que escribe Lanti es texto. Como cada anotación y cada campo de BibTeX ocupan su propia línea, se ve de un vistazo qué ha cambiado, y las fusiones casi nunca dan conflictos.

Los PDF de los artículos no suelen tener cabida en un repositorio público. Haz que Git los ignore al crear un proyecto:

```sh
lanti lib init --gitignore
```

Si ya tienes un proyecto, añade estas líneas a `.gitignore`:

```
/refs/**/*.pdf
/refs/**/*.epub
```

Quien reciba el repositorio puede ejecutar entonces el comando de abajo. Los PDF que vinieron de internet se descargan otra vez de la misma dirección, y se comprueba que son los mismos archivos:

```sh
lanti lib fetch
```

Los PDF que arrastraste tú no tienen dirección, así que envíalos por otro medio.

## Compartir con otras personas {#share}

Comparte la carpeta o el repositorio de Git. Cada anotación dice quién la añadió, con el nombre que figura en «Ajustes › General». Si el proyecto tiene un [estilo de cita](/es/docs/styles/#project), las citas salen iguales para todos. Lanti no tiene más funciones para trabajar en equipo.

## Lo que no se sincroniza {#local}

La página por la que vas y lo que has leído se recuerdan en cada ordenador por separado.

## Copia de seguridad {#backup}

Basta con una copia de la carpeta del proyecto. Lanti todavía es joven, así que no dejes de tener una.
