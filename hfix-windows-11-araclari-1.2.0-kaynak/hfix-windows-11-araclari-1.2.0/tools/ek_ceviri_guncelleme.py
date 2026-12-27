"""Guncelleme bolumu (Kayit Defteri, Yazilim Guncelleme, Surucu Guncelleme) menu basliklarinin
cevirilerini diller/<kod>.json dosyalarina yazar.

    python tools/ek_ceviri_guncelleme.py

Bu sayfalarin diger metinleri henuz cevrilmedi; karsiligi olmayan metin Ingilizce gosterilir.
Yeni ceviri eklemek icin asagidaki T sozlugune Ingilizce metni ve dillerdeki karsiliklarini ekleyin.
"""

import json
from pathlib import Path

DILLER = Path(__file__).resolve().parent.parent / "diller"

T = {
    "UPDATES": {
        "zh": "更新", "zh-tw": "更新", "es": "ACTUALIZACIONES", "pt": "ATUALIZAÇÕES", "de": "AKTUALISIERUNGEN",
        "fr": "MISES À JOUR", "ru": "ОБНОВЛЕНИЯ", "uk": "ОНОВЛЕННЯ", "it": "AGGIORNAMENTI", "nl": "UPDATES",
        "pl": "AKTUALIZACJE", "cs": "AKTUALIZACE", "id": "PEMBARUAN", "vi": "CẬP NHẬT", "ja": "更新",
        "ko": "업데이트", "ar": "التحديثات", "fa": "به‌روزرسانی‌ها",
    },
    "Registry Cleaner": {
        "zh": "注册表清理", "zh-tw": "登錄清理", "es": "Limpieza del registro", "pt": "Limpeza do registro",
        "de": "Registry-Bereinigung", "fr": "Nettoyage du registre", "ru": "Очистка реестра",
        "uk": "Очищення реєстру", "it": "Pulizia del registro", "nl": "Register opschonen",
        "pl": "Czyszczenie rejestru", "cs": "Čištění registru", "id": "Pembersih Registri",
        "vi": "Dọn dẹp Registry", "ja": "レジストリのクリーンアップ", "ko": "레지스트리 정리",
        "ar": "تنظيف السجل", "fa": "پاکسازی رجیستری",
    },
    "Software Update": {
        "zh": "软件更新", "zh-tw": "軟體更新", "es": "Actualización de programas", "pt": "Atualização de programas",
        "de": "Software-Updates", "fr": "Mise à jour des logiciels", "ru": "Обновление программ",
        "uk": "Оновлення програм", "it": "Aggiornamento programmi", "nl": "Software bijwerken",
        "pl": "Aktualizacja programów", "cs": "Aktualizace programů", "id": "Pembaruan Perangkat Lunak",
        "vi": "Cập nhật phần mềm", "ja": "ソフトウェアの更新", "ko": "소프트웨어 업데이트",
        "ar": "تحديث البرامج", "fa": "به‌روزرسانی نرم‌افزار",
    },
    "Driver Update": {
        "zh": "驱动程序更新", "zh-tw": "驅動程式更新", "es": "Actualización de controladores",
        "pt": "Atualização de drivers", "de": "Treiber-Updates", "fr": "Mise à jour des pilotes",
        "ru": "Обновление драйверов", "uk": "Оновлення драйверів", "it": "Aggiornamento driver",
        "nl": "Stuurprogramma's bijwerken", "pl": "Aktualizacja sterowników", "cs": "Aktualizace ovladačů",
        "id": "Pembaruan Driver", "vi": "Cập nhật trình điều khiển", "ja": "ドライバーの更新",
        "ko": "드라이버 업데이트", "ar": "تحديث برامج التشغيل", "fa": "به‌روزرسانی درایورها",
    },
}

for p in sorted(DILLER.glob("*.json")):
    code = p.stem
    if code == "en" or code.startswith("_"):
        continue
    d = json.loads(p.read_text(encoding="utf-8"))
    for en, tr in T.items():
        if code in tr:
            d[en] = tr[code]
    p.write_text(json.dumps(d, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(code, len(d))
