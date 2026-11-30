import { Redirect } from "expo-router";
import type { JSX } from "react";

/** Ruta antigua: la sección vive ahora en la pestaña Agenda. */
export default function RedirectCronologia(): JSX.Element {
  return <Redirect href={"/agenda"} />;
}
