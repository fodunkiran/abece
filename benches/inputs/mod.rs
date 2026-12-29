//! The texts every benchmark runs on: a short ASCII title, a short Turkish
//! title, and about four kilobytes of prose in each language, so that a
//! per-call cost and a per-byte cost can both be read off.
//!
//! The prose is everyday text that repeats nothing. A paragraph said over and
//! over teaches the processor its branches, and one made of capitals and
//! Turkish letters shows a fold at its best, neither of which real text does.

/// A short title with no byte above ASCII.
pub const ASCII_SHORT: &str = "The Lord of the Rings: The Fellowship of the Ring";

/// A Turkish title and its author, as a catalogue has them.
pub const TURKISH_SHORT: &str = "Saatleri Ayarlama Enstitüsü, Ahmet Hamdi Tanpınar";

/// About four kilobytes of English prose.
pub fn ascii_long() -> String {
    ENGLISH.to_string()
}

/// About four kilobytes of Turkish prose.
pub fn turkish_long() -> String {
    TURKISH.to_string()
}

/// Every input with its name, for a benchmark group.
pub fn all() -> Vec<(&'static str, String)> {
    vec![
        ("ascii-short", ASCII_SHORT.to_string()),
        ("turkish-short", TURKISH_SHORT.to_string()),
        ("ascii-4k", ascii_long()),
        ("turkish-4k", turkish_long()),
    ]
}

const TURKISH: &str = "\
Sabah erkenden evden çıktı. Gece yağan yağmur dinmiş, sokaktaki su birikintileri \
güneşte parlamaya başlamıştı. Köşedeki fırından iki simit aldı, birini yolda yedi, \
ötekini kâğıda sardırıp çantasına koydu. Otobüs her zamanki gibi geç geldi. Arka \
sıralardan birine oturup camdan dışarıyı seyretti; dükkânlar birer birer açılıyor, \
kepenklerin sesi caddeye yayılıyordu.

Kütüphaneye vardığında saat sekizi çeyrek geçiyordu. Kapıyı Nermin Hanım açtı. \
\"Bugün erkencisin,\" dedi, \"çayı yeni demledim.\" Birlikte içeri girdiler. Bir \
yerlerde kısık sesle radyo çalıyordu. Masanın üzerinde dünden kalan kitaplar \
duruyordu: eski bir atlas, cildi dağılmış bir sözlük, 1954 baskısı bir yemek kitabı. \
Hepsinin kaydı yapılacak, yıpranmış olanlar onarım için ayrılacaktı. Bu iş \
genellikle öğleye kadar sürerdi.

Öğleden önce iki ziyaretçi geldi. İlki, torununun ödevi için Selçuklu \
kervansaraylarını araştıran yaşlı bir adamdı. Ona raflardan üç kitap indirdiler; \
adam gözlüğünü takıp sayfaları ağır ağır çevirdi, arada bir not aldı. İkincisi, \
ilçenin eski fotoğraflarını arayan genç bir mimardı. Belediyenin 1938'de çektirdiği \
resimlerin bir kısmı bodrumdaki dolaplardaydı, ama hangi kutuda olduklarını kimse \
bilmiyordu. Aşağı inip tozlu kutuları tek tek açtılar. Sonunda çarşının, istasyonun \
ve yıkılan sinemanın fotoğrafları ortaya çıktı. Mimar giderken masaya bir avuç \
fındık bıraktı; babasının bahçesinden toplamıştı.

Öğle arasında parkta oturdu. Hava ısınmış, çocuklar havuzun başında toplanmıştı. \
Telefonu çaldı; arayan ablasıydı. Annelerinin kontrolü iyi geçmiş, doktor ilaçların \
yarısını kesmişti. Hafta sonu Bursa'ya gitmeye karar verdiler. Biletleri akşam \
alacaktı. Anneannelerinden kalan sandığı da konuştular; içindeki mektupları kimin \
saklayacağı hâlâ belli değildi. Simidin kalanını serçelere ufaladı, saatine baktı ve \
geri döndü.

Öğleden sonra kayıtlar bilgisayara geçirildi. Her kitap için yazarın adı, basım \
yılı, sayfa sayısı ve raf numarası yazılıyordu. En çok zaman alan, adları farklı \
biçimlerde yazılmış yazarları birleştirmekti. Aynı kişi bir kitapta soyadıyla, \
ötekinde yalnızca baş harfleriyle geçiyor, bir başkasında yanlış aktarılmış \
oluyordu. Nermin Hanım böyle durumlarda elindeki kalın deftere bakar, emin \
olmadığını kurşun kalemle işaretlerdi. \"Acele etme,\" derdi, \"yanlış kayıt, eksik \
kayıttan kötüdür.\" Bazen tek bir ad için yarım saat uğraştıkları oluyordu.

Saat dörtte müdür aradı. Bakanlıktan gelecek heyet salı günü binayı gezecek, onarım \
için ayrılan bütçeyi konuşacaktı. Çatı her kış akıtıyor, okuma salonundaki kalorifer \
iki yıldır çalışmıyordu. Eksiklerin listesini çıkarmaları, fotoğraflarını çekmeleri \
gerekiyordu. Birlikte bir kâğıda on yedi madde yazdılar. Son maddeye gelince \
güldüler, çünkü yıllardır istedikleri şey hiç değişmemişti: arka bahçeye bakan \
pencerenin önüne geniş bir masa.

Akşama doğru yağmur yeniden başladı. Kapıyı kilitlemeden önce salonu dolaştı, açık \
kalan lambayı söndürdü, ıslanmasın diye dergileri pencereden uzağa çekti. Durakta \
beklerken ertesi gün yapacaklarını not etti. Dağılmış sözlüğü ciltçiye götürecek, \
mimara bulduğu iki resmi gönderecek, Bursa için yer ayırtacaktı. Otobüs bu kez tam \
vaktinde geldi. Ön sıraya oturdu ve yol boyunca camdan süzülen damlaları izledi.

Evde ışıklar yanıyordu; kardeşi sofrayı kurmuş, çorbayı ısıtmıştı. Yemekte \
kutulardan çıkan sinema fotoğrafını gösterdi. Dedeleri o sinemada yıllarca \
makinistlik yapmıştı. Kapının önünde duran uzun boylu adamın o olup olmadığına karar \
veremediler. Kardeşi büyütece uzandı, lambayı yaklaştırdı, bir süre sessizce baktı. \
Sonra gülümsedi ve resmi çevirdi. Arkasında, silinmeye yüz tutmuş tek bir satır \
vardı: açılış günü, 12 Mayıs 1951.
";

const ENGLISH: &str = "\
She left the house early. The rain of the night had stopped, and the puddles in the \
street were beginning to shine in the sun. At the bakery on the corner she bought \
two rolls, ate one on the way and had the other wrapped in paper for her bag. The \
bus was late, as it always was. She sat down in one of the back rows and looked out \
of the window; one by one the shops were opening, and the noise of the shutters \
spread along the avenue.

It was a quarter past eight when she reached the library. Mrs. Hale opened the door. \
\"You are early today,\" she said, \"and I have only just made the tea.\" They went \
in together. Somewhere a radio was playing softly. The books of the day before were \
still lying on the table: an old atlas, a dictionary whose binding had come apart, a \
cookery book printed in 1954. All of them had to be entered in the catalogue, and \
the worn ones set aside for repair. It was work that usually lasted until noon.

Two visitors came before lunch. The first was an old man who was looking for \
something on medieval inns, for his grandson's homework. They took three books down \
from the shelves for him; he put on his glasses, turned the pages slowly and made a \
note now and then. The second was a young architect who wanted old photographs of \
the town. Some of the pictures the council had ordered in 1938 were in the cupboards \
in the cellar, but nobody knew in which box. They went down and opened the dusty \
boxes one after another. In the end the market, the railway station and the cinema \
that had been pulled down all came to light. As he left, the architect put a handful \
of hazelnuts on the table; they were from his father's garden.

She spent her lunch hour in the park. It had grown warm, and children were gathering \
around the pond. Her telephone rang; it was her sister. Their mother was well again, \
and the doctor had stopped half of her medicines. They decided to go to Bath at the \
weekend. She would buy the tickets in the evening. She broke up the rest of the roll \
for the sparrows, looked at her watch and walked back through the wet grass.

In the afternoon the records were typed into the computer. For every book they wrote \
down the author, the year, the number of pages and the place on the shelf. What took \
longest was bringing together the authors whose names had been written in different \
ways. The same person appeared by surname in one book, only by initials in the next, \
and misspelt in a third. In such cases Mrs. Hale looked into the thick notebook she \
kept, and marked in pencil whatever she was not sure of. \"Do not hurry,\" she would \
say, \"a wrong record is worse than a missing one.\" Sometimes a single name cost \
them half an hour.

At four the director called. A committee from the ministry would visit the building \
on Tuesday and talk about the money for the repairs. The roof leaked every winter, \
and the heating in the reading room had not worked for two years. They had to draw \
up a list of everything that was missing and take photographs of it. Together they \
filled a sheet of paper with seventeen points. At the last one they laughed, because \
what they had been asking for had not changed in years: a wide table in front of the \
window that looked out on the garden.

Towards evening it began to rain again. Before she locked the door she walked \
through the hall, put out a lamp that had been left on, and pulled the magazines \
away from the window so that they would not get wet. At the stop she wrote down what \
there was to do the next day. This time the bus was punctual. She took a seat in the \
front and watched the drops run down the glass all the way.

The lights were on at home; her brother had laid the table and warmed the soup. \
During the meal she showed him the photograph of the cinema. Their grandfather had \
run the projector there for many years. They could not decide whether he was the \
tall man who stood at the door. Her brother reached for the magnifying glass, moved \
the lamp closer and looked for a while without a word. Then he smiled and turned the \
picture over. On the back a single line, almost faded away, was written in pencil: \
opening day, 12 May 1951.
";
