// Diálogos de protección en euskera: borrado de pánico y frase de coacción.
import type { Catalog } from "../messages";

export const panic: Catalog["panic"] = {
  title: "Izu-ezabaketa",
  scope:
    "Gailu honetako biltegi zifratuak suntsitzera zoaz: espedienteak, sinadura-gakoak, eskaerak eta zain dauden irteerak. Ez da pasaesaldirik behar.",
  warning:
    "Ezin da desegin eta ez dago kopiarik. Lehendik egin dituzun entregak zabaltzeko aukera galduko duzu. Beste pertsona batzuek dagoeneko dituzten fitxategiak ez dira ezabatzen.",
  aftermath:
    "Amaitzean, aplikazioa hasierako pantailara itzultzen da mezurik gabe, instalatu berria balitz bezala. Arrazoizko ezabaketa da, ez forentsea: babeskopiak, sistemaren argazkiak edo diskoko arrastoak gera daitezke.",
  understood: "Ulertzen dut betiko ezabatuko dela.",
  cancel: "Itzuli ezabatu gabe",
  current: {
    source: "«Entrega bat prestatu» soilik ezabatu",
    viewer: "«Entrega bat egiaztatu» soilik ezabatu",
  },
  all: "Bi biltegiak ezabatu",
};

export const duress: Catalog["duress"] = {
  title: "Hertsapen-esaldia",
  purpose:
    "Bigarren esaldi bat da, norbaitek aplikazioa irekitzera behartzen zaituenerako. Modu hau desblokeatzean zurearen ordez idazten baduzu, bi moduetako biltegiak suntsitzen dira eta huts bat irekitzen da, instalazio berri batean bezala.",
  warning:
    "Ez dago abisurik, ezta atzera egiterik ere: idazten duenak, baita zuk zeuk nahi gabe ere, dena ezabatzen du. Ez zaitu babesten biltegia lehendik kopiatu duenaren edo zure benetako pasaesaldia ezagutzen duenaren aurrean.",
  secrecy:
    "Aplikazioak ez du adierazten lehendik bat gordeta dagoen, zure pantailari begira dagoenak ere jakin ez dezan. Beste bat gordetzeak aurrekoa ordezkatzen du. Modu honetarako soilik balio du.",
  current: "Biltegi honen zure uneko pasaesaldia",
  phrase: "Hertsapen-esaldia (zurea ez bezalakoa)",
  confirmation: "Errepikatu hertsapen-esaldia",
  cancel: "Itzuli",
  clear: "Hertsapen-esaldia kendu",
  clearBody:
    "Modu honek hertsapen-esaldirik badu, ez du gehiago funtzionatuko: desblokeatzean idazteak ez du ezer ezabatuko. Aplikazioak ez du adierazten bat zegoen ala ez.",
  save: "Hertsapen-esaldia gorde",
};
