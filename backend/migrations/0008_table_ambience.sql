-- A third kind of sound slot: ambience, which loops under the music.

ALTER TABLE table_sounds DROP CONSTRAINT IF EXISTS table_sounds_kind_check;
ALTER TABLE table_sounds ADD CONSTRAINT table_sounds_kind_check
    CHECK (kind IN ('music', 'ambience', 'sound'));
