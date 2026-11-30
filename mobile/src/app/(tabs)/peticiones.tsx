import { Redirect } from "expo-router";
import type { JSX } from "react";

/** Ruta antigua: la sección vive ahora en la pestaña Empresa. */
export default function RedirectPeticiones(): JSX.Element {
  return <Redirect href={{ pathname: "/empresa", params: { tab: "peticiones" } }} />;
}
