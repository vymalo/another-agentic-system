-- The list of everybody's reports on an answer, newest first (`answer_report_summaries`): a page starts
-- after the time and the id of the last report of the page before. `0069_answer_reports.sql` has the table.
--
-- Never edit an applied migration; add a new one.

CREATE INDEX answer_reports_created_idx ON answer_reports (created_at DESC, id DESC);
