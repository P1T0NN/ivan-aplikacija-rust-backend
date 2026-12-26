-- Custom field names are unique inside one organization, ignoring case ("Customer" and "customer" clash):
-- a sale saves its answers under the field's name, so two fields with the same name could not be told apart.
CREATE UNIQUE INDEX "saleFieldNameKey" ON "saleField" ("organizationId", lower("name"));
