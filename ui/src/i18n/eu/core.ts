// Textos de lo que dice el núcleo, en euskera. Cada entrada es la de la clave
// que el núcleo envía; los huecos `{nombre}` son los datos de esa clave.
import type { Catalog } from "../messages";

const notices: Catalog["core"]["notices"] = {
  locked: "Biltegia blokeatuta. Zirriborroak baztertu egin dira",
  vault_open: "Biltegia irekita. Pasaesaldiak ez du urruneko berreskuratzerik",
  case_removed:
    "Espedientea biltegi honetatik soilik ezabatu da. Partekatutako kopiek zure kontroletik kanpo jarraitzen dute",
  export_cancelled: "Bertan behera utzita. Ez da fitxategirik sortu",
  request_denied:
    "Eskaera gailu honetan soilik ukatu da. Ez da erantzunik sortu",
  file_written:
    "Fitxategia sortu da. Bidali kanal pribatu baten bidez. Honek ez du jaso izana berresten",
  file_pending:
    "Baliteke fitxategia gorde izana. Esportazioa errepika dezakezu irteeretatik",
  delivery_verified:
    "Sinadura bat dator barnean doan gakoarekin. Oraindik ez duzu hartu-agiria iturriarekin erkatu",
  grant_verified: "{position} mezua bat dator hasierako hartu-agiriarekin",
  already_verified: "Lehendik egiaztatuta zegoen. Espedientea ez da aldatu",
  codes_shown:
    "Erakutsi kode hauek beste gailuaren kamerari. Ez da fitxategirik idatzi eta honek ez du jaso izana berresten",
  codes_withdrawn:
    "Kodeak kendu dira. Irteerak erabilgarri jarraitzen du espediente honetan; erakusteak ez du jaso izana berresten",
  scan_started:
    "Zuzendu kamera beste gailuko kodeetara. Irudiak ez dira gordetzen",
  scan_cancelled: "Irakurketa bertan behera utzi da. Kamera itxi egin da",
  scan_done: "Kodeak irakurri dira. Kamera itxi egin da",
  duress_saved:
    "Hertsapen-esaldia gorde da. Norbaitek modu hau irekitzera behartzen bazaitu, idatzi zurearen ordez",
  duress_cleared: "Modu honek ez du jada hertsapen-esaldirik",
  wipe_unfinished:
    "Izu-ezabaketa bat osatu gabe dago: suntsitzeko eskatu zenuena gailu honetan egon daiteke oraindik. Errepikatu ezabaketa",
  demo_started:
    "Fikziozko elkarrizketa memorian. Ez da gordetzen, ezta esportatzen ere",
  demo_other_receipt:
    "Egiaztatzaileak beste hartu-agiria baztertu du. Azken baliozko irakurketari eta haren erreferentziari eusten zaie",
  demo_tampered:
    "Egiaztatzaileak aldatutako kopia baztertu du. Azken baliozko irakurketari eusten zaio. Lehen sinaduraren aurreko aldaketak egiaztapen honetatik kanpo geratzen dira",
  demo_granted:
    "Zabalkuntzak hasierako hartu-agiri berari eusten dio. {position} soilik gehitzen da",
  demo_denied:
    "Iturriaren erabaki lokala: ez da erantzunik sortu. {position} mezuak pribatu jarraitzen du",
};

const refusals: Catalog["core"]["refusals"] = {
  no_mode: "Aukeratu modu bat",
  other_mode: "Eragiketa hau beste moduari dagokio",
  unlock_first: "Desblokeatu biltegia",
  lock_first: "Blokeatu biltegia beste bat ireki aurretik",
  no_import: "Inportatu elkarrizketa bat",
  no_demo: "Ireki fikziozko adibidea",
  no_case: "Ireki espediente bat",
  no_draft: "Prestatu tarte bat",
  no_codes: "Ez dago koderik pantailan",
  review_range: "Berrikusi tartea",
  review_selection: "Berrikusi berriro hautapena",
  review_draft:
    "Berrikusi hartzailearen etiketa eta aukeratu gutxienez mezu bat",
  label_taken:
    "Badago etiketa hori duen espediente bat. Erabili beste bat hartzaile honentzat",
  review_request: "Berrikusi eskaera",
  review_delivery: "Berrikusi entrega",
  wrong_preview: "Ikuspegia ez dagokio erabaki honi",
  reopen_scanner: "Ireki berriro kode-irakurgailua",
  page_out_of_range: "Orrialdea mugetatik kanpo",
  unreadable_file: "Fitxategi bateraezina edo irakurtezina",
  only_requests: "Modu honetan eskaerak soilik irekitzen dira",
  only_deliveries:
    "Modu honetan entregak edo zabalkuntzak soilik irekitzen dira",
  repeat_phrase: "Errepikatu pasaesaldia biltegia sortzeko",
  confirm_wipe: "Berretsi ezabaketa jarraitzeko",
  confirm_delete: "Berretsi espediente hau ezabatu nahi duzula",
  monitor_unavailable: "Sistemaren blokeoaren kontrola ez dago erabilgarri",
  directory: "Ezin da direktorio pribatua prestatu",
  phrase_policy:
    "Berrikusi pasaesaldia eta haren berrespena ({min_chars} karakteretik {max_bytes} bytera)",
  demo_not_granted: "Baimendu lehenik fikziozko testuingurua",
  demo_verifier: "Saiakuntzak ez dio baliozko irakurketari eutsi",
  format: "Ezin da entrega hau irakurri",
  version: "Beste bertsio bateko formatua",
  limit: "Fitxategiak onartutako muga gainditzen du",
  profile: "Ezin izan da profila egiaztatu",
  internal: "Ezin izan da entrega sortu. Ez da ezer sortu",
  signature: "Ezin izan da entrega egiaztatu",
  unknown_receipt: "Kasu honen hasierako entrega falta da",
  receipt_conflict: "Erreferentzia ez dator bat gordeta duzunarekin",
  compare_mismatch: "Identifikatzaileak ez datoz bat. Berretsi iturriarekin",
  request_mismatch: "Ez dago mezu honi dagokion eskaerarik zain",
  already_exposed: "Posizio hori dagoeneko baimenduta dago espediente honetan",
  consent_required: "Berretsi tarte osoa ikusgai geratuko dela",
  filler: "Posizio hori betegarria da: ez dago partekatzeko mezurik",
  import_input:
    "Ezin izan da fitxategi hori ireki. Aukeratu elkarrizketa-fitxategi bat",
  import_size:
    "Fitxategiak {max_mebibytes} MiB-ko gehieneko tamaina gainditzen du. Ez da zatirik irakurri",
  import_encoding: "Fitxategia ez da UTF-8 testu irakurgarria",
  import_header: "Fitxategiak ez du esportatutako elkarrizketa baten formatua",
  import_count: "Fitxategiak {max_records} erregistro baino gehiago ditu",
  import_range:
    "Aukeratu fitxategiaren barruko tarte jarraitu bat, 1 eta {max_messages} mezu artekoa",
  import_barrier:
    "Tarteak gertaera bat, eranskin bat edo mezu desegoki bat zeharkatzen du. Aukeratu beste mutur batzuk",
  import_participants:
    "Tarteak {max_participants} parte-hartzaile baino gehiago ditu. Aukeratu txikiago bat",
  import_review: "Berrikuspena aldatu egin da. Berrikusi berriro tartea",
  import_date_order:
    "Adierazi lehenik fitxategiko datak egunarekin ala hilabetearekin hasten diren",
  import_json: "Fitxategia ez da Telegrameko txat baten esportazioa",
  codes_empty: "Ez dago kode gisa erakusteko ezer",
  codes_too_large:
    "Irteera hau handiegia da kode gisa erakusteko. Gorde fitxategi gisa",
  codes_frame: "Kode hori ez dagokio SealedLinesen truke bati",
  codes_version:
    "Kodeek beste bertsio bateko formatua darabilte. Erabili fitxategi bidezko trukea",
  codes_foreign:
    "Kode hori beste bidalketa bati dagokio. Utzi irakurketa bertan behera eta hasi berriro",
  codes_digest:
    "Irakurritako kodeek ez dute bidalketa oso bat osatzen. Irakurketa berriro hasten da",
  codes_image: "Ezin izan da kameraren irudia irakurri",
  vault_exists: "Biltegia badago lehendik. Ez da ordezkatu",
  vault_unopenable: "Ezin da biltegia ireki",
  vault_engine: "Zifratze lokala ez dago erabilgarri",
  vault_mode: "Biltegia beste modu batena da",
  vault_busy: "Biltegia beste saio batean irekita dago",
  vault_write: "Ezin izan da eragiketa gorde",
  vault_wipe:
    "Ezin izan da ezabaketa osatu. Baliteke biltegiak gailu honetan jarraitzea. Saiatu berriro",
  vault_wipe_residue:
    "Biltegia ezin da jada ireki, baina ezabatu gabeko fitxategiak geratzen dira datuen karpetan. Saiatu berriro edo ezabatu eskuz",
  duress_current: "Biltegiaren uneko pasaesaldia ez da zuzena",
  duress_same:
    "Hertsapen-esaldiak biltegiaren pasaesaldia ez bezalakoa izan behar du",
  duress_write: "Ezin izan da aldaketa gorde. Ez da ezer aldatu",
  finish_draft:
    "Elkarrizketa bat edo zirriborro bat erdizka dago. Amaitu edo baztertu jarraitu aurretik",
  destination_taken:
    "Badago izen hori duen fitxategi bat, eta ez da ordezkatzen. Gorde beste izen batekin edo beste karpeta batean. Ez da ezer gorde",
};

const rejections: Catalog["core"]["rejections"] = {
  unauthorized_window: "Baimenik gabeko leihoa",
  task_failed: "Ezin izan da eragiketa osatu",
  controller_poisoned: "Berrabiarazi aplikazioa",
};

const warnings: Catalog["core"]["warnings"] = {
  continuation: "Jarraipenak dituen mezua: berrikusi haren mugak",
  ambiguous_date:
    "Data anbiguoa: egunaren eta hilabetearen ordena zuk adierazi duzu",
  clock_backwards: "Ordua atzera doa: TXT fitxategiaren ordenari eusten zaio",
  delimiters: "Hainbat mugatzaile: berretsi gorputza non hasten den",
  invisible: "Karaktere ikusezinak edo bi norabidekoak daude",
  similar_labels:
    "Antzeko etiketak daude: parte-hartzaileak ez dira bateratzen",
  edited:
    "Editatutako mezua: esportatutako testuari eusten zaio, bere markarekin",
  forwarded: "Birbidalitako mezua: ezizena birbidali zuenarena da",
};

const labels: Catalog["core"]["labels"] = {
  receipt: "Hartu-agiria: {short_id}…",
};

export const core: Catalog["core"] = {
  notices,
  refusals,
  rejections,
  warnings,
  labels,
};
