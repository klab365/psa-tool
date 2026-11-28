# Glossar

## PKCE

**PKCE** (ausgesprochen „Pixie“, *Proof Key for Code Exchange*) ist eine
Erweiterung des OAuth-2.0-Autorisierungscode-Ablaufs. Sie schützt den
Anmeldevorgang insbesondere bei Anwendungen, die kein geheimes Client-Passwort
sicher speichern können – etwa CLI-Programme.

Die Anwendung erzeugt einen zufälligen **Code-Verifier** und leitet daraus
einen **Code-Challenge** ab. Beim Öffnen der Anmeldeseite sendet sie den
Challenge mit. Beim anschließenden Token-Austausch muss sie zusätzlich den
ursprünglichen Verifier vorlegen. Ein abgefangener Autorisierungscode allein
reicht dadurch nicht aus, um ein Zugriffstoken zu erhalten.

Im `psa-tool` wird PKCE für die Browser-Anmeldung verwendet. Die Bibliothek
`oauth2` erzeugt dabei den Challenge; HTTP-Anfragen und der Token-Austausch
werden separat mit `reqwest` ausgeführt.

## OAuth 2.0

Ein Autorisierungsprotokoll, mit dem eine Anwendung begrenzten Zugriff auf
Dienste im Namen einer angemeldeten Person erhält, ohne deren Passwort selbst
zu verwalten.

## Autorisierungscode

Ein kurzlebiger Code, den der Identitätsanbieter nach erfolgreicher Anmeldung
an die Anwendung zurückgibt. Die Anwendung tauscht ihn gegen ein Zugriffstoken
aus. PKCE bindet diesen Austausch an den ursprünglichen Anmeldevorgang.

## Zugriffstoken (Access Token)

Ein zeitlich begrenzter Berechtigungsnachweis, den die Anwendung an API-
Anfragen anhängt.

## Erneuerungstoken (Refresh Token)

Ein länger verwendbarer Berechtigungsnachweis, mit dem die Anwendung ein neues
Zugriffstoken anfordern kann, ohne dass die Person sich sofort erneut anmelden
muss. Er muss besonders sorgfältig geschützt werden.

## Dependabot

Ein GitHub-Dienst, der Abhängigkeiten eines Projekts auf bekannte
Sicherheitslücken prüft und Aktualisierungen vorschlagen kann.

## Abhängigkeit (Dependency)

Eine externe Bibliothek, die ein Projekt verwendet. In Rust werden direkte
Abhängigkeiten in `Cargo.toml` festgelegt; `Cargo.lock` hält die konkret
aufgelösten Versionen fest.

## rustls

Eine TLS-Bibliothek für Rust. TLS schützt die Verbindung zwischen dem Programm
und einem Server, zum Beispiel durch Verschlüsselung und Prüfung des
Serverzertifikats.
