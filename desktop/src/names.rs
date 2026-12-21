//! Коды -> названия для табло. Чего нет в таблице, показывается кодом.

fn find(table: &[(&str, &'static str)], code: &str) -> Option<&'static str> {
    table.iter().find(|(k, _)| *k == code).map(|(_, v)| *v)
}

pub fn airport(code: &str) -> Option<&'static str> {
    find(AIRPORTS, code)
}
pub fn airline(code: &str) -> Option<&'static str> {
    find(AIRLINES, code)
}
pub fn aircraft(code: &str) -> Option<&'static str> {
    find(AIRCRAFT, code)
}

#[cfg(test)]
pub fn all() -> impl Iterator<Item = &'static str> {
    AIRPORTS.iter().chain(AIRLINES).chain(AIRCRAFT).map(|(_, v)| *v)
}

const AIRPORTS: &[(&str, &str)] = &[
    ("TLV", "TEL AVIV"), ("ETM", "EILAT"), ("HFA", "HAIFA"),
    ("ATH", "ATHENS"), ("SKG", "THESSALONIKI"), ("HER", "HERAKLION"), ("RHO", "RHODES"), ("LCA", "LARNACA"), ("PFO", "PAPHOS"),
    ("CDG", "PARIS CDG"), ("ORY", "PARIS ORLY"), ("NCE", "NICE"), ("MRS", "MARSEILLE"), ("LYS", "LYON"),
    ("SOF", "SOFIA"), ("VAR", "VARNA"), ("BOJ", "BURGAS"), ("BUD", "BUDAPEST"), ("PRG", "PRAGUE"), ("VIE", "VIENNA"), ("SZG", "SALZBURG"),
    ("FCO", "ROME"), ("MXP", "MILAN MALPENSA"), ("BGY", "MILAN BERGAMO"), ("VCE", "VENICE"), ("NAP", "NAPLES"), ("VRN", "VERONA"), ("PMO", "PALERMO"), ("CTA", "CATANIA"), ("BLQ", "BOLOGNA"),
    ("FRA", "FRANKFURT"), ("MUC", "MUNICH"), ("BER", "BERLIN"), ("CGN", "COLOGNE"), ("LEJ", "LEIPZIG"), ("HAM", "HAMBURG"), ("DUS", "DUSSELDORF"), ("STR", "STUTTGART"),
    ("OTP", "BUCHAREST"), ("CLJ", "CLUJ-NAPOCA"), ("IAS", "IASI"), ("RMO", "CHISINAU"), ("KIV", "CHISINAU"),
    ("LHR", "LONDON HEATHROW"), ("LTN", "LONDON LUTON"), ("LGW", "LONDON GATWICK"), ("STN", "LONDON STANSTED"), ("MAN", "MANCHESTER"),
    ("WAW", "WARSAW"), ("KRK", "KRAKOW"), ("KTW", "KATOWICE"), ("WRO", "WROCLAW"), ("GDN", "GDANSK"),
    ("AMS", "AMSTERDAM"), ("BRU", "BRUSSELS"), ("LGG", "LIEGE"), ("LUX", "LUXEMBOURG"), ("ZRH", "ZURICH"), ("GVA", "GENEVA"), ("BSL", "BASEL"),
    ("BCN", "BARCELONA"), ("MAD", "MADRID"), ("AGP", "MALAGA"), ("LIS", "LISBON"), ("OPO", "PORTO"),
    ("CPH", "COPENHAGEN"), ("ARN", "STOCKHOLM"), ("OSL", "OSLO"), ("HEL", "HELSINKI"), ("RIX", "RIGA"), ("VNO", "VILNIUS"), ("TLL", "TALLINN"),
    ("BEG", "BELGRADE"), ("ZAG", "ZAGREB"), ("TIV", "TIVAT"), ("TGD", "PODGORICA"), ("SKP", "SKOPJE"), ("TIA", "TIRANA"),
    ("TBS", "TBILISI"), ("BUS", "BATUMI"), ("KUT", "KUTAISI"), ("EVN", "YEREVAN"), ("GYD", "BAKU"),
    ("SVO", "MOSCOW SVO"), ("VKO", "MOSCOW VNUKOVO"), ("DME", "MOSCOW DOMODEDOVO"), ("ZIA", "MOSCOW ZHUKOVSKY"), ("LED", "ST PETERSBURG"),
    ("AER", "SOCHI"), ("MRV", "MINERALNYE VODY"), ("MSQ", "MINSK"), ("TAS", "TASHKENT"), ("ALA", "ALMATY"),
    ("DXB", "DUBAI"), ("DWC", "DUBAI WORLD CTR"), ("AUH", "ABU DHABI"), ("AMM", "AMMAN"), ("CAI", "CAIRO"),
    ("ADD", "ADDIS ABABA"), ("ZNZ", "ZANZIBAR"), ("SEZ", "SEYCHELLES"), ("JNB", "JOHANNESBURG"),
    ("JFK", "NEW YORK JFK"), ("EWR", "NEWARK"), ("MIA", "MIAMI"), ("FLL", "FORT LAUDERDALE"), ("BOS", "BOSTON"), ("LAX", "LOS ANGELES"), ("SFO", "SAN FRANCISCO"),
    ("ORD", "CHICAGO"), ("ATL", "ATLANTA"), ("IAD", "WASHINGTON"), ("YYZ", "TORONTO"), ("YUL", "MONTREAL"),
    ("BKK", "BANGKOK"), ("HKT", "PHUKET"), ("NRT", "TOKYO NARITA"), ("HND", "TOKYO HANEDA"), ("HKG", "HONG KONG"), ("PEK", "BEIJING"), ("PVG", "SHANGHAI"), ("ICN", "SEOUL"),
    ("DEL", "DELHI"), ("BOM", "MUMBAI"), ("GOI", "GOA"), ("HAN", "HANOI"), ("MNL", "MANILA"),
];

const AIRLINES: &[(&str, &str)] = &[
    ("ELY", "El Al"), ("ISR", "Israir"), ("AIZ", "Arkia"), ("ICL", "Challenge Airlines"), ("CHG", "Challenge Airlines"),
    ("WZZ", "Wizz Air"), ("RYR", "Ryanair"), ("EZY", "easyJet"), ("EJU", "easyJet"), ("TRA", "Transavia"), ("VLG", "Vueling"), ("EWG", "Eurowings"),
    ("BBG", "Bluebird Airways"), ("CYF", "TUS Airways"), ("CYP", "Cyprus Airways"), ("AEE", "Aegean"), ("SEH", "Sky Express"),
    ("TVS", "Smartwings"), ("HYM", "HiSky"), ("HYS", "HiSky"), ("ROT", "TAROM"), ("LZB", "Bulgaria Air"),
    ("DLH", "Lufthansa"), ("CFG", "Condor"), ("AUA", "Austrian"), ("SWR", "SWISS"), ("BEL", "Brussels Airlines"), ("KLM", "KLM"), ("AFR", "Air France"),
    ("BAW", "British Airways"), ("VIR", "Virgin Atlantic"), ("IBE", "Iberia"), ("AEA", "Air Europa"), ("TAP", "TAP"), ("ITY", "ITA Airways"), ("LOT", "LOT"),
    ("FIN", "Finnair"), ("SAS", "SAS"), ("BTI", "airBaltic"), ("ASL", "Air Serbia"),
    ("AHY", "AZAL"), ("AZG", "Silk Way West"), ("TGZ", "Georgian Airways"), ("UZB", "Uzbekistan Airways"),
    ("ETH", "Ethiopian"), ("ETD", "Etihad"), ("UAE", "Emirates"), ("FDB", "flydubai"), ("RJA", "Royal Jordanian"),
    ("UAL", "United"), ("DAL", "Delta"), ("AAL", "American"), ("ACA", "Air Canada"), ("AIC", "Air India"), ("CHH", "Hainan Airlines"),
    ("HFY", "Hi Fly"), ("BOX", "AeroLogic"), ("DHK", "DHL Air"), ("BCS", "DHL"), ("FDX", "FedEx"), ("UPS", "UPS"),
];

const AIRCRAFT: &[(&str, &str)] = &[
    ("A318", "Airbus A318"), ("A319", "Airbus A319"), ("A320", "Airbus A320"), ("A321", "Airbus A321"),
    ("A19N", "Airbus A319neo"), ("A20N", "Airbus A320neo"), ("A21N", "Airbus A321neo"),
    ("A332", "Airbus A330-200"), ("A333", "Airbus A330-300"), ("A338", "Airbus A330-800neo"), ("A339", "Airbus A330-900neo"),
    ("A343", "Airbus A340-300"), ("A359", "Airbus A350-900"), ("A35K", "Airbus A350-1000"), ("A388", "Airbus A380"),
    ("BCS1", "Airbus A220-100"), ("BCS3", "Airbus A220-300"),
    ("B733", "Boeing 737-300"), ("B734", "Boeing 737-400"), ("B737", "Boeing 737-700"), ("B738", "Boeing 737-800"), ("B739", "Boeing 737-900"),
    ("B38M", "Boeing 737 MAX 8"), ("B39M", "Boeing 737 MAX 9"),
    ("B744", "Boeing 747-400"), ("B748", "Boeing 747-8"), ("B752", "Boeing 757-200"), ("B762", "Boeing 767-200"), ("B763", "Boeing 767-300"),
    ("B772", "Boeing 777-200"), ("B77L", "Boeing 777F/200LR"), ("B77W", "Boeing 777-300ER"),
    ("B788", "Boeing 787-8"), ("B789", "Boeing 787-9"), ("B78X", "Boeing 787-10"),
    ("E170", "Embraer 170"), ("E190", "Embraer 190"), ("E195", "Embraer 195"), ("E290", "Embraer E190-E2"), ("E295", "Embraer E195-E2"),
    ("AT72", "ATR 72"), ("AT75", "ATR 72-500"), ("AT76", "ATR 72-600"), ("CRJ2", "CRJ-200"), ("CRJ9", "CRJ-900"),
    ("IL76", "Ilyushin Il-76"), ("T204", "Tupolev Tu-204"), ("C130", "C-130 Hercules"), ("C30J", "C-130J"),
    ("GL5T", "Global 5000"), ("GLEX", "Global Express"), ("GL7T", "Global 7500"), ("GLF4", "Gulfstream IV"), ("GLF5", "Gulfstream V"), ("GLF6", "Gulfstream G650"), ("GA7C", "Gulfstream G700"),
];
