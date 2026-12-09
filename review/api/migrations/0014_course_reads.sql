-- Course review (step 7, PR 7C): when each person last saw each course's comments and decisions, as
-- `thread_reads` does for suggestions. Reply events on courses are worked out from `course_comments` and the
-- audit log against this; nothing else is stored. The owner applies this by hand (npm run migrate in review/api).

CREATE TABLE course_reads (
  user TEXT NOT NULL,
  course_id TEXT NOT NULL REFERENCES courses (id),
  read_at TEXT NOT NULL,
  PRIMARY KEY (user, course_id)
);
