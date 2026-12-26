#!/usr/bin/env bash
# Fills in a campaign on a running play table from the command line.
#
# Commands:
# - campaigns: list the campaigns with their ids and join codes
# - new NAME: create a campaign
# - story CAMPAIGN FILE: import a story file
# - load NAME FILE: create a campaign and import a story file into it, in one step
# - picture CAMPAIGN KIND NAME FILE: file a picture as a character, a location or an item
# - sound CAMPAIGN KIND NAME [LINK]: make a music, ambience or sound slot, or set its link
# - gaps CAMPAIGN: list what the campaign is still missing
# - notes: list the Keeper's notes with their ids
# - note TITLE [LINK] [TEXT]: keep a note, with a link, some text, or both
# - note-picture NOTE FILE: put a picture into a note
#
# Settings come from the environment: KEEPER_KEY is the key the server printed or was given,
# and TABLE_URL is the server's address, http://127.0.0.1:8080 when unset.

set -euo pipefail

TABLE_URL="${TABLE_URL:-http://127.0.0.1:8080}"

# Description: Runs the command named on the command line.
# Inputs: the command and its arguments.
# Outputs: the server's reply on standard output. The exit status is 1 for a wrong command.
main() {
  local command="${1:-}"
  [ "$#" -gt 0 ] && shift
  case "$command" in
    campaigns) call GET /table/campaigns ;;
    new)
      need 1 "$#" "new NAME"
      call POST /table/campaigns -H 'content-type: application/json' \
        --data "{\"name\":\"$(json_text "$1")\"}"
      ;;
    story)
      need 2 "$#" "story CAMPAIGN FILE"
      call PUT "/table/campaigns/$1/story" -H 'content-type: text/plain; charset=utf-8' \
        --data-binary "@$2"
      ;;
    load)
      need 2 "$#" "load NAME FILE"
      local made
      made="$(call POST /table/campaigns -H 'content-type: application/json' \
        --data "{\"name\":\"$(json_text "$1")\"}")"
      echo "$made"
      call PUT "/table/campaigns/$(printf '%s' "$made" | cut -d '"' -f 4)/story" \
        -H 'content-type: text/plain; charset=utf-8' --data-binary "@$2"
      ;;
    picture)
      need 4 "$#" "picture CAMPAIGN character|location|item NAME FILE"
      call PUT "/table/campaigns/$1/pictures/$2/$(slug "$3")/file?name=$(url_text "$3")" \
        -H "content-type: $(picture_type "$4")" --data-binary "@$4"
      ;;
    sound)
      need 3 "$#" "sound CAMPAIGN music|ambience|sound NAME [LINK]"
      local body="{\"name\":\"$(json_text "$3")\""
      [ "$#" -ge 4 ] && body="$body,\"url\":\"$(json_text "$4")\""
      call PUT "/table/campaigns/$1/sounds/$2/$(slug "$3")" -H 'content-type: application/json' \
        --data "$body}"
      ;;
    gaps)
      need 1 "$#" "gaps CAMPAIGN"
      call GET "/table/campaigns/$1/gaps"
      ;;
    notes) call GET /table/notes ;;
    note)
      need 1 "$#" "note TITLE [LINK] [TEXT]"
      local note="{\"title\":\"$(json_text "$1")\""
      [ "$#" -ge 2 ] && [ -n "$2" ] && note="$note,\"url\":\"$(json_text "$2")\""
      [ "$#" -ge 3 ] && note="$note,\"body\":\"$(json_text "$3")\""
      call POST /table/notes -H 'content-type: application/json' --data "$note}"
      ;;
    note-picture)
      need 2 "$#" "note-picture NOTE FILE"
      call PUT "/table/notes/$1/picture" -H "content-type: $(picture_type "$2")" \
        --data-binary "@$2"
      ;;
    *)
      sed -n '2,17p' "$0" | sed 's/^# \{0,1\}//'
      exit 1
      ;;
  esac
  echo
}

# Description: Sends one request to the server with the Keeper's key.
# Inputs: the HTTP method, the path, and any further curl arguments.
# Outputs: the reply's body. A reply of 400 or above ends the script with curl's status.
call() {
  local method="$1" path="$2"
  shift 2
  curl --silent --show-error --fail-with-body -X "$method" "$TABLE_URL$path" \
    -H "x-keeper-key: ${KEEPER_KEY:?set KEEPER_KEY to the key the server printed}" "$@"
}

# Description: Stops the script when a command has too few arguments.
# Inputs: the number needed, the number given, and the usage line to print.
# Outputs: none.
need() {
  if [ "$2" -lt "$1" ]; then
    echo "usage: $0 $3" >&2
    exit 1
  fi
}

# Description: Makes a slot id from a name, by the same rule the server uses.
# Inputs: the name.
# Outputs: the name in lower case with letters, digits and hyphens only.
# Constraints: it handles plain Latin letters. The server makes the id again from whatever
# is sent, so the two always agree for such names.
slug() {
  printf '%s' "$1" | tr '[:upper:]' '[:lower:]' | sed 's/[^a-z0-9 -]//g; s/ /-/g'
}

# Description: Escapes text for use inside a JSON string.
# Inputs: the text.
# Outputs: the text with backslashes and double quotes escaped.
json_text() {
  printf '%s' "$1" | sed 's/\\/\\\\/g; s/"/\\"/g'
}

# Description: Escapes text for use in a URL's query string.
# Inputs: the text.
# Outputs: the text with every byte outside letters, digits and -._~ percent-encoded.
url_text() {
  local LC_ALL=C text="$1" out="" char index
  for ((index = 0; index < ${#text}; index++)); do
    char="${text:index:1}"
    case "$char" in
      [a-zA-Z0-9.~_-]) out+="$char" ;;
      *) out+=$(printf '%%%02X' "'$char") ;;
    esac
  done
  printf '%s' "$out"
}

# Description: Names the content type of a picture file from its extension.
# Inputs: the file's path.
# Outputs: the content type. An unknown extension is sent as PNG.
picture_type() {
  case "$(printf '%s' "$1" | tr '[:upper:]' '[:lower:]')" in
    *.jpg | *.jpeg) echo image/jpeg ;;
    *.webp) echo image/webp ;;
    *.gif) echo image/gif ;;
    *) echo image/png ;;
  esac
}

main "$@"
