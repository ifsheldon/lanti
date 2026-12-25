# Comparativa de rendimiento

Lanti arranca 7 veces más rápido que Zotero, busca más del doble de rápido y, con diez artículos abiertos, usa la cuarta parte de la memoria.

## Resultados {#results}

| | Lanti | Zotero 11.0 |
|---|---:|---:|
| Arranque, 500 referencias | 115 ms | 864 ms |
| Arranque, 5000 referencias | 199 ms | 1039 ms |
| Búsqueda, 500 referencias | 33 ms | 78 ms |
| Búsqueda, 5000 referencias | 36 ms | 110 ms |
| Memoria, solo la biblioteca, 500 referencias | 171 MB | 385 MB |
| Memoria, solo la biblioteca, 5000 referencias | 188 MB | 432 MB |
| Memoria, con diez PDF abiertos | 365 MB | 1548 MB |
| De ella, el controlador gráfico | 81 MB | 112 MB |

Medido el 25 de diciembre de 2026. Cada número es una mediana: de diez ejecuciones en el arranque y la búsqueda, y de cinco en la memoria.

## Cómo lo medimos {#method}

Ejecutamos una versión de desarrollo de Lanti y Zotero 11.0 en el mismo ordenador con Linux y una tarjeta gráfica NVIDIA, en ventanas de 1920×1080, con las mismas referencias y los mismos PDF, y los dos dibujando con la tarjeta gráfica.

- **Arranque:** desde que se abre la app hasta que aparece la primera referencia en pantalla.
- **Búsqueda:** la búsqueda en sí, hasta que los resultados están en pantalla. Zotero espera primero medio segundo después de que dejas de escribir. Pulsamos Intro, con lo que busca de inmediato, así que esa espera no se cuenta.
- **Memoria:** todo lo que usa la app, sin contar la memoria de la tarjeta gráfica. La parte del controlador gráfico son los archivos del propio controlador, que carga cualquier app que dibuje con la tarjeta.

## Ten en cuenta {#caveats}

- Las dos apps se habían abierto antes. El primer arranque después de encender el ordenador tarda más, y no lo medimos.
- Es un solo ordenador. No hemos medido en macOS ni en Windows.
- Tus números serán distintos según tu ordenador y tu biblioteca.

Los scripts y el método completo son públicos y están [en docs/perf, en el código fuente](https://github.com/ifsheldon/lanti/tree/lanti/docs/perf) (en chino).
