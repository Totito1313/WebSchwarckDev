// Entrada de la app. Los avisos se cargan antes que las pantallas: cuando Android
// despierta la app cerrada para mirar si hay algo nuevo, no se pinta ninguna y
// expo-router no llega a cargar _layout.tsx.
import "./src/lib/avisos";
import "expo-router/entry";
